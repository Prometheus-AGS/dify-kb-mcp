# Prometheus Platform Vision — Part 2: Flint Realtime & Agent-Native Communication
## Session: 2026-03-26 | Source: Claude Project — travisjames.ai

---

## Flint Realtime: Beyond Supabase Realtime

Supabase Realtime is a Phoenix (Elixir) server. Replacing it in Rust allows extending the
channel model — video, WebRTC, and OpenAI Realtime become first-class citizens.

**The channel multiplexing protocol:** One WebSocket connection per client, all channel types
multiplexed. Channel address types:

| Address | Description |
|---|---|
| `realtime:db:{schema}:{table}` | Postgres WAL changes |
| `realtime:broadcast:{topic}` | Ephemeral pub/sub (Supabase compat) |
| `realtime:presence:{room}` | Connection state + heartbeat |
| `realtime:agent:{task_id}` | UAR PMPO event stream |
| `realtime:room:{room_id}` | WebRTC SFU room |
| `realtime:voice:{session_id}` | AI voice / OpenAI Realtime protocol |

---

## Channel 4: Agent Events (New Primitive)

The `AgentEvent` stream is available over:
- GraphQL subscription (GQL clients)
- Realtime WebSocket channel (lightweight clients, mobile, Flint SDK)

Event types cover the full PMPO lifecycle:
- `SpecStarted`, `PlanGenerated`, `TaskDispatched`
- `ThinkingDelta`, `ToolCall`, `ToolResult`, `OutputDelta`
- `StepCompleted`, `ReflectResult`, `TaskCompleted`, `TaskFailed`
- `ApprovalRequired`, `ContextRequest` (human-in-the-loop)

This replaces Supabase Realtime for AI workloads. Instead of `{table: "messages", type: "INSERT"}`
you get semantically rich agent events. Supabase has no equivalent.

---

## Channel 5: WebRTC SFU (str0m)

`str0m` is the pure Rust WebRTC implementation — no C bindings, no libwebrtc.
It provides the SFU (Selective Forwarding Unit) primitive for rooms.

**Room events include agent-specific primitives:**
- `AgentJoined { agent_id, agent_type }` — AI participant in room
- `AgentAudioTrack { agent_id, track_id }` — when AI is speaking

WebRTC signaling (offer/answer/ICE) flows through the Realtime WebSocket channel.
RTP/RTCP forwarding is handled by the str0m drive loop.

---

## Channel 6: AI Voice / OpenAI Realtime Protocol

Implements the **same WebSocket protocol as OpenAI Realtime API** so existing client SDKs
work against your stack, but the AI call goes to your model backend (local via UAR or cloud).

**Voice session pipeline:**
1. Client sends base64 PCM16 audio via `InputAudioBufferAppend`
2. VAD (silero-vad via ort/tract) detects speech end
3. Transcription via whisper.cpp (candle) or cloud STT
4. Route to UAR — gets full PMPO agent context, MCP tools, Surreal Memory
5. Response stream → TTS → audio delta events back to client

**Extension events not in OpenAI spec:**
- `AgentSpeechStarted/Done` — know when AI is talking
- `AgentToolCall` — forwarded to client AND executed by UAR

---

## The Compound Use Case Nobody Else Can Do

```
User is in a video meeting (WebRTC room)
  Agent is also "in the room" as an AI participant
  User says: "pull up the HotSeater contract scope"
  Voice session → UAR → MCP tool call → pgforge query (RLS enforced)
  Agent responds verbally + emits tool call event to all participants
  Postgres Changes event fires → all clients update their UI
  Other participants see the agent's tool call in real time
  via their Agent Events channel subscription
```

This entire flow runs through one WebSocket connection per client, one auth token, one RLS model.

---

## Flint Realtime Crate Structure

```
flint-realtime/
├── src/
│   ├── channels/
│   │   ├── postgres.rs     # WAL → LISTEN/NOTIFY → fan-out
│   │   ├── broadcast.rs    # ephemeral pub/sub (Supabase compat)
│   │   ├── presence.rs     # heartbeat + state tracking (Moka/Valkey)
│   │   ├── agent.rs        # UAR event bridge
│   │   ├── media.rs        # str0m SFU rooms
│   │   └── voice.rs        # OpenAI Realtime protocol impl
│   ├── mux.rs              # WS connection multiplexer
│   ├── router.rs           # channel address parser + dispatch
│   └── auth.rs             # Flint Gate JWT validation
```

---

## Presence: Moka vs Valkey

For single-instance deployments: `moka` pure-Rust in-memory cache handles presence state
entirely in-memory without Redis. For clustered deployments: Valkey (Redis-compatible,
MIT license) with `fred` Rust client for cross-node presence sync.
