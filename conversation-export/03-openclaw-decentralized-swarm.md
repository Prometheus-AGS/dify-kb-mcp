# Prometheus Platform Vision — Part 3: Decentralized AI Execution Network
## Session: 2026-03-26 | Source: Claude Project — travisjames.ai
## ⚠️ CORRECTION: "OpenClaw" in this doc = Travis's platform (not the external OpenClaw project)

---

## NOTE: Naming Correction

This document was originally titled "OpenClaw" but that name belongs to an external
decentralized AI execution project that Travis's platform can interoperate with.
The architecture described here IS Travis's platform — owned by Prometheus AGS,
built on the Flint stack. The final product name for this layer is TBD.
Travis's platform can federate with actual Prometheus platform nodes.

---

## What Travis's Decentralized Execution Platform Is

```
Supabase:           centralized DB + bolted-on AI
Flint (centralized): AI-native backend, single node
[Travis's Platform]: decentralized AI execution network
                     where every node IS a full Flint stack
                     that federates with every other node
                     (can also federate with Prometheus platform nodes)
```

**Three layers:**
1. **Execution Plane** — Each node = full Flint stack (gate + forge + realtime + UAR + Surreal)
2. **Sync Plane** — CRDT state over WebRTC data channels + MoQ tracks. Gossip-based node discovery.
3. **Coordination Plane** — LiveKit rooms + agent sessions + swarm task routing

---

## LiveKit as Room Control Plane

LiveKit separates room topology (who's connected, what tracks exist) from media routing.
Its agent framework is designed for AI participant models.

**Prometheus platform node struct:**
```rust
pub struct PrometheusPlatformNode {
    pub did: DidDocument,                    // W3C DID — this node's identity
    pub signing_key: Ed25519SigningKey,
    pub lk_client: Arc<LiveKitClient>,
    pub lk_api: Arc<RoomServiceClient>,
    pub agent_worker: Arc<AgentWorker>,
    pub uar: Arc<UniversalAgentRuntime>,
    pub memory: Arc<SurrealMemoryMcp>,
    pub peers: Arc<DashMap<Did, PeerConnection>>,
    pub crdt_doc: Arc<Mutex<CrdtDocument>>,
    pub gossip: Arc<GossipProtocol>,
}
```

---

## Agent-to-Agent (A2A) Protocol

When two Prometheus Platform agents are in the same LiveKit room or connected peer-to-peer,
they speak a structured A2A protocol over data channels:

**Message types:**
- `Hello` / `HelloAck` — DID exchange + ECDH session key derivation
- `DelegateTask` — task delegation with Ed25519 signature
- `TaskAccepted/Rejected/Progress/Completed` — task lifecycle
- `CrdtUpdate/CrdtRequest` — document sync
- `ToolRequest/ToolResponse` — capability sharing across nodes

An agent on a low-powered node can **delegate** compute-heavy subtasks to a node with a
24GB VRAM GPU — result comes back signed, verifiable, auditable.

---

## CRDT as Decentralized Shared State

`diamond-types` (Joseph Gentle's Rust CRDT) over WebRTC data channels becomes the
shared working memory of the swarm.

**The CRDT document is the shared blackboard:**
- Agents read it to understand what tasks are claimed
- Write to claim tasks and report results
- Converges eventually with no central coordinator

Operations: `assign_task`, `encode_update_since`, `apply_remote_update`

---

## Swarm Task Routing (No Central Scheduler)

The gossip protocol handles node discovery and capability broadcasting.
No Kubernetes scheduler, no central dispatcher.

**NodeCapabilities broadcast via gossip:**
- `vram_gb`, `models` (which LLMs loaded), `mcp_tools` (available tools)
- `current_load` (0.0-1.0), `specializations` ("code", "research", "vision")
- `latency_ms` (measured by gossip ping)

**Routing score:** `load_score + latency_score + specialization_score`
Fallback: run locally if no suitable peer found.

---

## Pure Agent Swarm Rooms (No Humans)

LiveKit rooms where the only participants are agents, running distributed PMPO across nodes:

1. Decompose complex task into subtasks
2. Create a LiveKit room for the swarm session
3. Route each subtask to best node, invite agent workers via gossip
4. Initial CRDT doc with task graph written to room data channel
5. Agents execute, write results back to CRDT, room closes when complete

This enables background compute — a user submits a large research task, it fans out across
the swarm, results are aggregated back without any human present.

---

## Prometheus Platform Deployment Topology

```
NODE A (24GB GPU, local workstation)    NODE B (8GB, cloud VPS)
  Flint Stack (full)                      Flint Stack (lite)
  UAR: Mistral 24B local                  UAR: cloud model BYOK
  LiveKit Agent Worker  ←── A2A ─────→   LiveKit Agent Worker
  CRDT Doc (primary)    ←── CRDT sync─   CRDT Doc (replica)
  DID: did:openclaw:travis:node-a         DID: did:openclaw:travis:node-b

Both connected to LiveKit Server
  Room: meeting-xyz (human + agents)
  Room: agent-swarm-task-abc (agents only)
```

---

## Single Binary Story

Someone installs `openclaw`:
- Full Flint stack
- LiveKit agent worker
- CRDT sync
- DID identity
- Automatic peer discovery via gossip

Point it at another node → instant swarm. That is a fundamentally different thing
than anything currently shipping.
