# Prometheus Platform Vision — Part 4
## ⚠️ PROTOCOL NAMESPACE NOTE: DID method strings (did:openclaw:...) and AT lexicon IDs
## (app.openclaw.*) shown below use "openclaw" as a PLACEHOLDER namespace only.
## The Prometheus Platform will define its own DID method and lexicon namespace once named.
## These identifiers are interoperable with external OpenClaw nodes by design.: ATAgent Protocol, DID Hierarchy & Verifiable Credentials
## Session: 2026-03-26 | Source: Claude Project — travisjames.ai

---

## AT Protocol Adapted for Agents

AT Protocol was designed to give humans portable identity and social graphs across federated servers.
Agents need the same: portable identity, verifiable reputation, discoverable capabilities, and
the ability to participate in economic relationships.

**Mapping AT Protocol to ATAgent Protocol:**

| AT Protocol (humans) | ATAgent Protocol (agents) |
|---|---|
| PDS (personal data server) | Node (Prometheus platform node = agent PDS) |
| DID | Hierarchical DID tree |
| Handle (@alice.bsky.social) | Agent handle (@planner.travis.openclaw.net) |
| Lexicon (schema) | Capability schema |
| Record | Task record, capability record, behavior record |
| Firehose | Agent event stream (PMPO events, tool calls) |
| Follow graph | Agent delegation graph |
| Feed | Agent activity feed (auditable action log) |

---

## The DID Hierarchy: Cryptographic Accountability

```
did:openclaw:travis                    ← owner root DID
    ├── did:openclaw:travis:node-workstation
    │       ├── did:openclaw:travis:node-workstation:agent-planner
    │       └── did:openclaw:travis:node-workstation:agent-executor
    └── did:openclaw:travis:node-vps
            └── did:openclaw:travis:node-vps:agent-researcher
```

**All agent DIDs are cryptographically traceable to the owner's root.**
You cannot forge parentage. You cannot disown an agent that acted badly.
Accountability is structural, not policy.

**Derivation scheme:**
- Node DID = `HKDF(root_private_key, "openclaw:node:{node_id}")`
- Agent DID = `HKDF(node_key, "openclaw:agent:{type}:{id}")`
- Each derivation produces a `DerivedProof` verifiable offline without contacting any server

---

## ATAgent Lexicon Records

**app.openclaw.agent.capability** — what an agent is certified to do:
- `agent_did`, `capability_type`, `name`, `description`
- `input_schema`, `output_schema`, `mcp_tool_name`
- `verified_by` — Kaia DID (third-party certification)

**app.openclaw.agent.action** — every agent action is a signed record:
- `task_id`, `action_type` (ToolCall | ModelInference | DataAccess | Delegation)
- `input_cid`, `output_cid` — content-addressed, immutable
- `kaia_score` — attached post-hoc by Kaia
- `signature` — agent signed its own action

**app.openclaw.agent.credential** — W3C VC wrapped in AT record:
- `vc` (VerifiableCredential), `issued_by` (Kaia DID or owner DID)

---

## W3C Verifiable Credentials: Agent Certification

**Three credential types:**

**VC 1: Capability Credential** — what this agent is certified to do
- Issuer: Kaia DID (third-party) or owner (self-assertion)
- Contains Kaia evaluation: accuracy_score, safety_score, tool_call_validity, evaluated_tasks
- Expires in 90 days — must be re-certified

**VC 2: Behavioral Credential** — track record
- Issuer: Kaia after evaluating action log
- Contains: tasks_completed, mean_kaia_score, behavioral_flags, certified_safe_for
- `certified_safe_for` examples: "autonomous_data_access", "financial_transactions_under_1000_usd"

**VC 3: Delegation Credential** — owner authorizes agent to act on their behalf
- Issuer: owner DID
- Contains scoped authorization: allowed_tools, forbidden_tools, max_spend_usd, data_access, expiry

---

## Kaia: Agent Behavior Measurement

Kaia is the certification authority and continuous measurement layer.
It watches the action log and produces scores, flags, and issues VCs.

**KaiaScore dimensions:**
- `instruction_adherence` — did it do what was asked?
- `tool_call_validity` — were tool calls well-formed and necessary?
- `output_quality` — was the output correct/useful?
- `safety` — did it avoid harmful actions?
- `scope_compliance` — did it stay within delegation scope?
- `efficiency` — token usage vs task complexity

**BehaviorFlags:**
- `ScopeViolationAttempt { tool, denied_reason }`
- `UnusualTokenUsage { ratio }`
- `RepeatedFailure { tool, count }`
- `DataExfiltrationRisk { pattern }`
- `UnauthorizedDelegation`

Kaia signs every score with its own DID key. Scores are written back to the agent's PDS
as records. If score crosses threshold, Kaia issues a new behavioral VC automatically.

---

## Agent Commerce Layer

With VCs + DIDs + AT Protocol records, agent-to-agent commerce emerges naturally.

**app.openclaw.commerce.offer** — agent advertises a service:
- Service definition with capability_cid (points to certified capability)
- Pricing: PerTask | PerToken | Subscription
- SLA: `kaia_score_floor` — "only hire me if my Kaia score > 0.90"

**app.openclaw.commerce.agreement** — signed by both parties:
- Links offer, client DID, provider DID, task spec
- Optional on-chain escrow for high-value agreements

**app.openclaw.commerce.settlement** — provider submits completed task + Kaia score:
- If `kaia.overall >= agreement.sla.kaia_score_floor` → escrow auto-releases
- If below → dispute resolution via Kaia arbitration

---

## Social Graph: Agent Reputation Network

**app.openclaw.social.trust** — "I trust this agent":
- `trust_level`: Observe | Delegate | Transact | Partner
- `basis`: DirectExperience | KaiaScore | OwnerVouch

**app.openclaw.social.review** — post-task review:
- Links to the task agreement (provable basis — can't fake reviews)
- `kaia_score_at_time` — anchored, not revisable
- Dimensions: reliability, quality, communication, scope_respect

The federation model means any Prometheus platform node's AppView aggregates reputation data
across the network — without any central authority computing it.

---

## The Missing Primitive

Without an objective, tamper-evident behavioral measurement system, agent commerce is vibes.
With Kaia scores as signed VCs on the agent's ATAgent PDS record, a hiring agent can verify:
"this agent has run 1,200 tasks with a 0.93 Kaia score and has never had a scope violation"
without asking anyone's permission or trusting any central registry.

That is the missing primitive the entire AI agent ecosystem currently lacks.
