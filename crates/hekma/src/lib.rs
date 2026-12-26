mod cli;
mod error;
mod exit_code;
mod install_channel;
#[cfg(feature = "top")]
#[doc(hidden)]
pub mod top;
mod ui;
mod update_check;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use ui::color::{ColorChoice, ColorWhen};

// The license is a custom one (LICENSE, `license-file` in the manifests), so
// Cargo exposes no `CARGO_PKG_LICENSE` value for it (that env is empty under
// `license-file`); the title is stated literally instead.
const HELP_FOOTER: &str = concat!(
    "License: Apache License Version 2.0 (Apache-2.0)",
    "\nRepository: ",
    env!("CARGO_PKG_REPOSITORY")
);

const SELF_UPDATE_AFTER_HELP: &str = "\
Details:
  Updates the hekma binary using the current install channel. Homebrew installs run
  brew upgrade, Cargo installs run cargo install --force, and manual binary
  installs download and verify the latest GitHub Release archive.
  After an update, a host serving the state directory is asked to move onto
  the new binary in place (on Unix). Only agents in their own Shim
  (HEKMA_SHIM=1) keep running; every agent the host holds directly is stopped.
  --no-restart skips that.

Example:
  hekma self-update";

const SERVE_AFTER_HELP: &str = "\
Details:
  Runs the long-running Service Host over one state directory: adopts every
  live agent at open, then waits. Every serve also binds a loopback local
  endpoint for the hekma CLI (recorded in <state-dir>/control.json); while a
  host serves the directory, every `hekma agent` write goes through it — and
  when none does, the first write starts one in the background. On SIGTERM (or Ctrl+C) every RUNNING agent
  is stopped through the bounded graceful ladder (--stop-window <secs>,
  default 30, bounded 1..=86400), each outcome surfaced, and only then does
  the host exit. Hosted children inherit ONLY their manifest-declared
  environment plus a minimal OS-baseline floor (process plumbing — Unix
  PATH/HOME; Windows SystemRoot/SystemDrive/ComSpec/TEMP/TMP/PATH), never
  the host shell's ambient variables. A second `hekma serve` on the same
  state directory is refused naming the holder PID (exit 2); a crashed
  host's stale lock file re-acquires.

Examples:
  hekma serve
  hekma serve --stop-window 10
  hekma serve --metering-listen 8400 --state-dir ~/agents-state
  hekma serve --listen 127.0.0.1:8477 --bearer-secret CONTROL_BEARER
  hekma serve --otlp-endpoint http://127.0.0.1:4318 \\
      --otlp-headers authorization=secret:OTLP_AUTH

The Control API (--listen + --bearer-secret, both or neither) exposes the
unstable v0 HTTP/JSON surface — fleet, per-instance lifecycle/config/status,
and events (SSE + cursor pull) — guarded by the resolved bearer token. Beyond
loopback it requires TLS (--tls-cert + --tls-key); see
https://hekma.ktesio.dev/docs/control-api/.";

const AGENT_AFTER_HELP: &str = "\
Details:
  An agent is a third-party program you run — a personal agent such as Hermes
  Agent or OpenClaw, or a coding agent such as OpenCode or GitHub Copilot CLI —
  that hekma launches, supervises, meters, and budgets as a process.
  Manages Agent Instances in the Fleet. register creates an isolated Agent Home
  under a unique name from an agent's executable (--command), a built-in kind
  (--kind) or a manifest adapter (--manifest <dir-or-file>), and writes the
  config keys given with --set in the same step; everything is validated before
  any state is written. It prints the Agent Home path and the effective per-OS
  Capability Declaration. kinds lists the built-in kinds and the agents of
  the Adapter Gallery, with the command each needs and how far it is tested. start launches a registered instance
  (its state becomes running); stop requests a graceful shutdown and escalates to
  a forced kill after the window (--timeout <secs>, default 30), leaving no
  surviving process. pause/resume suspend and resume a running instance with
  honest per-OS semantics: a guaranteed pause really suspends the process (SIGSTOP
  on Unix), a best-effort pause proceeds cooperatively and prints a visible
  qualifier note, and an unsupported pause fails fast quoting the Capability
  Declaration. remove deletes the registry entry and, with --delete, the Agent
  Home too (--retain, the default, keeps it); list shows the Fleet; show renders
  one instance's effective capabilities and runtime status. Both list and show
  accept --json for a machine-readable document (usage is real token totals from
  the Usage Ledger; an instance with no budget set shows '—' in the table and null
  in JSON). config set writes a key to the Agent Instance layer (validated at write
  time — an unknown key outside the agent.* pass-through namespace is rejected
  with the nearest valid key suggested, and nothing is persisted); config get
  prints the effective (resolved) config, where a key set at the instance layer
  overrides the same key at the kind/engine-default layer, every time;
  each value names its source layer (a Source column, or a source field with
  --json), and starting an instance persists an effective-config snapshot in the
  Agent Home. A secret:NAME value is resolved from the environment or the engine
  secrets file at start and delivered to the agent, but is MASKED in config get,
  the snapshot, logs, and events; config get --reveal is the sole way to
  print it unmasked. Removing a running instance requires --force.

Examples:
  hekma agent kinds
  hekma agent register coder --command opencode --args acp
  hekma agent register demo --kind mock
  hekma agent register my-agent --manifest ./my-agent
  hekma agent start my-agent
  hekma agent pause my-agent
  hekma agent resume my-agent
  hekma agent stop my-agent --timeout 10
  hekma agent show demo
  hekma agent list
  hekma agent list --json
  hekma agent config set demo model gpt-4
  hekma agent config set demo agent.api_key secret:OPENAI_KEY
  hekma agent config get demo
  hekma agent config get demo model
  hekma agent config get demo --json
  hekma agent config get demo --reveal
  hekma agent remove demo --delete";

const REGISTER_AFTER_HELP: &str = "\
Kinds (--kind):
  acp     Any agent that speaks the Agent Client Protocol (ACP)
  hermes  The Hermes gateway (deprecated: use --command hermes-acp)
  mock    A fixture for trying out commands; it cannot be started

Agents for the acp kind:
  opencode            --command opencode --args acp
  GitHub Copilot CLI  --command copilot --args --acp
  Hermes Agent        --command hermes-acp
  Claude Code         --command claude-agent-acp  (third-party adapter)
  Gemini CLI          --command gemini --args --acp
  Cursor CLI          --command agent --args acp
  goose               --command goose --args acp
  Codex               --command codex-acp  (third-party adapter)
  Crush               --command crush-acp  (third-party adapter)
  See which are on your PATH, and how far each is tested: hekma agent kinds

Details:
  Quote several arguments as one text: --args \"acp --pure\". What follows --args
  is always its value, even when it starts with a dash.
  --command, --args and --set are written with the registration as one step: if
  any is refused, nothing is registered. --set takes every key that `hekma agent
  config set` takes; give a secret by name (secret:NAME), never its value.
  Token and dollar limits count only metered agents: an acp agent needs
  metering.upstream_base_url, or to report its own usage.

Examples:
  hekma agent register coder --command opencode --args acp
  hekma agent register coder --command opencode --args acp --set labels.team=core
  hekma agent register my-agent --manifest ./my-agent";

const RUN_AFTER_HELP: &str = "\
Details:
  A Run is one unit of agent work with a stable run id, a Control Depth,
  labels, budgets and a Run Status. Starting an agent creates its supervised
  Run; a Restart Policy relaunch keeps it. open starts a child Run under a
  Run (--parent <run-id>) or under an agent's open Run (--parent <agent>):
  a Host's unit of work inside that agent's process. The child's usage
  counts on every ancestor and every ancestor's ceilings apply; its own
  ceilings (--token-budget, --dollar-cap) take the warn Breach Action.
  --label key=value adds caller labels; --external-id makes a retried open
  return the same Run. close ends a child Run and every Run beneath it,
  revoking their keys; show prints any Run.
  open --print-key also issues the child's Run Key and refresh credential
  and prints them once: they are not stored and cannot be shown again.
  keys lists a Run's credentials (token ids and states, never a key);
  revoke-keys revokes them, and by default every credential issued under
  them (--no-cascade keeps the child Runs' keys). Every verb accepts --json.

Examples:
  hekma run open --parent my-agent --label task=review --token-budget 20000
  hekma run show run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
  hekma run close run_01JZ6Q9G3S8V2X7K4M1N5P0R2T --json
  hekma run keys run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
  hekma run revoke-keys run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";

const LABEL_AFTER_HELP: &str = "\
Details:
  A label set here is bound to the Run: it outranks the agent's labels
  configuration and any label the Run set about itself, and it stays with
  the Run across a crash relaunch (a new start opens a new Run without it).
  remove takes back a label set here; if the agent's configuration binds the
  same key, its value returns. A label that comes from the configuration is
  changed with hekma agent config set, and a label the Run set about itself
  cannot be removed here.
  The target is a run id, an agent (its open Run), or --selector
  key=value[,key=value...], which matches every open Run carrying all those
  labels. When a Selector matches more than one Run, the set is listed and
  you are asked to confirm (--yes skips the question; without a terminal the
  command is refused unless --yes is given); --dry-run shows each Run's change
  and writes nothing. Each Run reports its own result; the exit code is the
  first failure's (3 not found, 4 refused by the Run's state or labels, 2 an
  invalid request). A Selector may match at most 1000 Runs.

Examples:
  hekma label set my-agent team=core
  hekma label set run_01JZ6Q9G3S8V2X7K4M1N5P0R2T env=prod --json
  hekma label set --selector team=core,env=prod tier=gold --dry-run
  hekma label remove --selector team=core tier --yes";

const RECONCILE_AFTER_HELP: &str = "\
Details:
  The figures are the Run's confirmed totals for the Run and its descendants,
  as a provider's invoice or your own gateway states them. They are stored
  beside Hekma's estimated figures and never replace them; `hekma run show`
  prints both, each labelled, with the drift between them. The newest
  submission is the current one. Resubmitting the same --ref with the same
  figures changes nothing; with different figures it is refused (exit 4).
  Without --ref the reference is built from the figures, --source and --note,
  so an identical re-run is a replay and a changed note or source is a new
  submission. The submission is recorded as submitted by the Operator. A Run
  that retention compacted can no longer be reconciled (exit 4). Budgets keep
  acting on the estimated figures.";

const RETENTION_AFTER_HELP: &str = "\
Details:
  With no option, prints both windows and what compaction has done; it reads
  the state directory and starts nothing. An ended Run is kept in full for the
  Run window (7 days unless set), then reduced to its usage totals, labels and
  end cause; a Run with an open descendant waits for it. Per-call records are
  kept for the calls window (7 days unless set), then their file is deleted
  whole. A change goes through the local Service Host, which compacts once a
  day and when it starts.";

const SWEEP_AFTER_HELP: &str = "\
Details:
  With no option, prints the sweep settings; it reads the state directory and
  starts nothing. The Service Host's sweeper marks a Run `silent` (with the
  going-silent Anomaly, naming when it will end) when its Lease lapsed, or when
  it holds none, is in scope and saw no traffic for the idle window, and ends a
  Run that stayed silent for the silent window. The scope `wire` (the default)
  reads wire Runs only; `wire-and-children` also reads the Runs opened with
  `hekma run open`. A process-owning Run is never swept, nor is a Run while one
  beneath it had a call or heartbeat within the idle window, holds a live
  Lease, or is held or paused (a silent one returns to active); a Run the sweep
  ends takes every Run beneath it. A change goes through the local Service Host
  and applies at the next sweep tick (within 5 seconds); each window must be
  between the sweep interval (5 seconds) and 30 days.";

const SET_VERB_AFTER_HELP: &str = "\
Details:
  The target is an agent, a run id, or --selector key=value[,key=value...],
  which matches every open Run carrying all those labels. On the Run that
  owns an agent's process the verb is the agent's own. On a Run that owns no
  process and has a wire path (a child Run, a binding's Run, an announced
  client), the verb acts on its model calls: pause holds them, resume
  releases them, and stop and drain refuse them and end the Run. A Run with
  no wire path whose calls reach the proxy only through a Run Key is refused,
  and the refusal names hekma hold, release or reject, which act on those
  calls. Closing or ending a Run ends every Run beneath it too. Any other Run
  is refused, naming its depth. A child held only
  because an ancestor is held or paused cannot be resumed: the refusal names
  that ancestor. When a Selector matches more than one Run, the set is
  listed and you are asked to confirm (--yes skips the question; without a
  terminal the command is refused unless --yes is given); --dry-run shows
  each Run's outcome and changes nothing. Each Run reports its own result;
  the exit code is the first failure's (3 not found, 4 refused by the Run's
  state or depth, 2 an invalid request). A Selector may match at most 1000
  Runs. start and send take no Selector: a Selector matches open Runs, so
  there is nothing to start, and send carries text to one agent.

Examples:
  hekma agent stop my-agent
  hekma agent stop --selector team=core --dry-run
  hekma agent pause run_01JZ6Q9G3S8V2X7K4M1N5P0R2T
  hekma agent drain --selector team=core --yes --json
  hekma run close --selector task=review --yes";

const BUDGET_AFTER_HELP: &str = "\
Details:
  show prints a Run's limits: each ceiling with where it comes from (run,
  instance, policy:<name>, default), its usage, the headroom, the Breach
  Action and any latched breach. set writes limits on the Run itself: they
  outrank the agent's budget configuration and every Policy for that limit.
  A limit set here belongs to the Run: it ends with the Run, and a new start
  opens a new Run without it. For limits every future Run should carry, set
  the agent's budget.* configuration or a Policy. A ceiling raised above the
  usage re-arms its breach and lifts a matching block at once; one lowered to
  or below the usage breaches at once. Before such a change, set shows each
  Run that would breach, the usage against the new ceiling and what the
  Breach Action does to the next call, and asks Continue? [y/N] on a
  terminal; --yes skips the question, and with no terminal the warning goes
  to stderr and the change goes ahead. Cumulative ceilings go on an agent's
  own Run only. The target is a run id, an agent (its open Run), or
  --selector key=value[,key=value...]; with a Selector, set confirms like
  every set-taking verb. show with a Selector, or with no target at all,
  lists the Runs as hekma ps --all does (every open Run and those ended in
  the last 7 days), paged with --limit and --cursor.

Examples:
  hekma budget show my-agent
  hekma budget show --selector team=core --limit 20
  hekma budget set my-agent --tokens-per-run 500000
  hekma budget set run_01JZ6Q9G3S8V2X7K4M1N5P0R2T --dollars-per-run 3.00 --breach-action pause
  hekma budget set --selector team=core --clear tokens-per-run --yes";
const POLICY_AFTER_HELP: &str = "\
Details:
  A Policy sets limits for every open Run its Selector matches by bound
  label; the default Policy fills what nothing else sets. A create, change
  or delete applies to every matched open Run at once: a ceiling that ends
  up at or below a Run's usage breaches it now. Before such a write, the
  command shows each Run that would breach, the usage against the new
  ceiling and what the Breach Action does to the next call, and asks
  Continue? [y/N] on a terminal; --yes skips the question, and with no
  terminal the warning goes to stderr and the write goes ahead. --dry-run
  writes nothing and lists the Runs the write would breach.

Examples:
  hekma policy create nightly --selector team=research --tokens-per-run 2000000
  hekma policy change nightly --tokens-per-run 500000 --dry-run
  hekma policy change default --rate-for gpt-4.1 --rate-input 2.00 --rate-output 8.00
  hekma policy delete nightly --yes";
const PS_AFTER_HELP: &str = "\
Details:
  The Runs that need you, newest first. The default view lists a Run iff it
  carries an Anomaly (an ended Run only inside the 7-day ended-Run window)
  or a held, silent or stale status; healthy open Runs are counted in the
  footer, not listed. --all lists every Run inside the window. The CONTROL
  column shows the Control Depth (supervised (no wire) for an agent whose
  model calls skip the metering proxy); the RUN column shows the agent's
  name on process-owning rows and the run id on child Runs. ANOMALIES shows
  the breach Anomaly with each latched Breach Action (breach[block]) beside
  the others; LABELS marks caller labels. BUDGET is a meter of the Run's
  tightest resolved limit (amber from 80%, red from 100%, past the tick when
  over), with what is left of it. USAGE is the Run's subtree tokens and
  derived dollars (an estimate); HEADROOM is what remains against the Run's
  resolved ceilings, naming the Policy that set them and, on process-owning
  rows, the cumulative token headroom. Every dollar figure is an estimate
  and appears only where a Rate prices them.

  --selector key=value[,key=value...] filters by label (bound or caller
  alike) in either view. --limit N pages (default 50, at most 1000; 0 means
  the maximum); when another page exists the footer prints the exact
  --cursor value that continues the listing. The table follows the
  terminal width: when it is too narrow, whole columns drop, lowest priority
  first, and a stderr note names them (--wide shows every column); below 60
  columns each Run prints as a card. --json carries every figure whole.
  A read-only read: no host is started and nothing is written. Exit codes:
  2 an invalid selector, cursor or limit; 1 a store failure; 0 otherwise —
  an empty listing included.

Examples:
  hekma ps
  hekma ps --selector team=core,env=prod
  hekma ps --all --limit 100
  hekma ps --cursor dnVuXzFfMDEx --json";

const STATUS_AFTER_HELP: &str = "\
Details:
  One screen: the Service Host (HOST), the metering proxy (PROXY), the Fleet
  (FLEET), the Runs that need you (RUNS) and whether an update is out
  (UPDATE). It never starts a host: the host is found through control.json,
  and the state is read read-only. The UPDATE row reads the last passive
  check's cache only, never the network (HEKMA_NO_UPDATE_CHECK,
  KTESIO_NO_UPDATE_CHECK and CI=true turn checks off). Exit 0 whatever it
  finds.

Examples:
  hekma status
  hekma status --json";

const EVENTS_AFTER_HELP: &str = "\
Details:
  A live tail of the running Service Host's event stream, one line per event
  (times in UTC), or one NDJSON record per line with --json:
  {\"schema_version\":1,\"seq\":N,\"event\":{...}}. The host's own markers
  (lagged, filter-error, replay-error) are records with \"seq\": null. It never
  starts a host: with none running it exits 1. --since <seq> resumes after an
  event's seq; a seq the outbox no longer holds, or one past its tail, exits
  2. When the host shuts down the stream ends and the command exits 0.

Examples:
  hekma events
  hekma events --selector env=prod --kinds transition,budget_breach
  hekma events --since 120 --json";

#[cfg(feature = "top")]
const TOP_AFTER_HELP: &str = "\
Details:
  A live view of the Fleet: every open Run, attention first (an Anomaly, then
  held, silent and stale), with its budget meter and burn rate, the live
  events, and tabs for the Fleet, Policies, calls and the Service Host. enter
  opens a Run's budget, usage, events and its agent's log, read from this
  machine's disk. With none running it reads the state directory every 2 s,
  and it moves to a host when one starts.
  Actions: p pause, r resume, h hold, u release, d drain, t stop, w reject,
  c close, v reroute, b budget, e labels; space marks Runs, * takes every Run
  the Selector matches. Anything that ends, parks or breaches a Run, or
  touches more than one, asks first with the host's plan and the matching
  CLI command; only y confirms (enter never does). resume, release and a
  label edit act at once and leave an undo line. The first action with no
  host asks before it starts one. Quitting does not cancel an action the
  host is working on. --read-only turns every action key off, never starts a
  host, and hides the log.
  --host https://... watches a remote host, with its bearer token from
  --bearer-secret NAME (the environment, then secrets.toml) and extra roots
  from --ca-cert; the agent log is not available remotely.
  It needs a terminal on stdin and stdout and refuses under CI (exit 2);
  hekma ps --json and hekma events give the same data in line mode. ? lists
  the keys; q or ctrl-c quits. If the terminal is left raw after a kill,
  reset restores it.

Examples:
  hekma top
  hekma top --selector env=prod
  hekma top --read-only --limit 500
  hekma top --host https://fleet.example:7420 --bearer-secret FLEET_TOKEN";

const WHY_AFTER_HELP: &str = "\
Details:
  Why an agent or a Run is in its state (a breach, with the config key that
  sets the crossed limit and where the limit came from; a hold; a paused
  agent; a held parent; an end; an anomaly) and the command that undoes it.
  The engine works it out; the CLI only prints it. The target is an agent's
  name, a Run id, or the end of one (6 or more characters). Exit codes: 3 no
  such agent or Run, 2 an ambiguous suffix or a malformed name, 0 otherwise.

Examples:
  hekma why pay-triage
  hekma why s3hsj3 --json";

const DOCTOR_AFTER_HELP: &str = "\
Details:
  Checks the state directory (the owner-only files in it), the control file,
  the host's build, the state database's schema, whether any Policy sets a
  Rate, the host's handoff check, and the terminal (colour, UTF-8, width),
  each with a fix line. Checks only a running host can answer are marked
  host-only when none runs: doctor never starts one. Exit 1 when a check
  fails, 0 otherwise.

Examples:
  hekma doctor
  hekma doctor --json";

#[derive(Parser)]
#[command(
    name = "hekma",
    version,
    about = "The control plane for agent workloads — run, see and steer AI agents",
    after_help = HELP_FOOTER
)]
struct Cli {
    /// When to colour output: auto follows NO_COLOR, CLICOLOR_FORCE and
    /// TERM=dumb, then whether each stream is a terminal; always and never
    /// override them
    #[arg(long, value_enum, value_name = "WHEN", global = true, default_value_t = ColorWhen::Auto)]
    color: ColorWhen,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum Commands {
    /// Update the hekma binary
    #[command(
        name = "self-update",
        about = "Update the hekma binary",
        after_help = SELF_UPDATE_AFTER_HELP
    )]
    SelfUpdate {
        /// Replace the binaries only: do not ask a running host to move
        /// onto the new binary in place
        #[arg(long)]
        no_restart: bool,
    },
    /// Manage Agent Instances in the Fleet
    #[command(
        about = "Manage Agent Instances in the Fleet",
        after_help = AGENT_AFTER_HELP
    )]
    Agent {
        #[command(subcommand)]
        command: AgentCommands,
    },
    /// Open, close and show Runs
    #[command(about = "Open, close and show Runs", after_help = RUN_AFTER_HELP)]
    Run {
        #[command(subcommand)]
        command: RunCommands,
    },
    /// Bind and unbind labels on Runs
    #[command(about = "Bind and unbind labels on Runs", after_help = LABEL_AFTER_HELP)]
    Label {
        #[command(subcommand)]
        command: LabelCommands,
    },
    /// Show and set the limits of Runs
    #[command(about = "Show and set the limits of Runs", after_help = BUDGET_AFTER_HELP)]
    Budget {
        #[command(subcommand)]
        command: BudgetCommands,
    },
    /// Set limits for the Runs a Selector matches
    #[command(
        about = "Set limits for the Runs a Selector matches",
        after_help = POLICY_AFTER_HELP
    )]
    Policy {
        #[command(subcommand)]
        command: PolicyCommands,
    },
    /// Manage the metering proxy's endpoint bindings
    #[command(about = "Manage the metering proxy's endpoint bindings")]
    Binding {
        #[command(subcommand)]
        command: BindingCommands,
    },
    /// Show or change the metering proxy's settings
    #[command(about = "Show or change the metering proxy's settings")]
    Proxy {
        #[command(subcommand)]
        command: ProxyCommands,
    },
    /// Read the metering proxy's per-call records
    #[command(about = "Read the metering proxy's per-call records")]
    Calls {
        #[command(subcommand)]
        command: CallsCommands,
    },
    /// Hold a Run's model calls at the metering proxy
    #[command(about = "Hold a Run's model calls at the metering proxy")]
    Hold {
        /// A run id (or use --selector)
        target: Option<String>,
        /// Every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Show what would change; change nothing
        #[arg(long)]
        dry_run: bool,
        /// Act on several Runs without asking
        #[arg(long)]
        yes: bool,
        /// Print the results as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Release a held Run's model calls
    #[command(about = "Release a held Run's model calls")]
    Release {
        /// A run id (or use --selector)
        target: Option<String>,
        /// Every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Show what would change; change nothing
        #[arg(long)]
        dry_run: bool,
        /// Act on several Runs without asking
        #[arg(long)]
        yes: bool,
        /// Print the results as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Send a Run's model calls to another binding route
    #[command(about = "Send a Run's model calls to another binding route")]
    Reroute {
        /// A run id (or use --selector)
        target: Option<String>,
        /// Every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// The route to send the calls to (`<binding>/<route>`)
        #[arg(long, value_name = "BINDING/ROUTE")]
        via: Option<String>,
        /// Send the calls back to the Run's own upstream
        #[arg(long)]
        off: bool,
        /// Show what would change; change nothing
        #[arg(long)]
        dry_run: bool,
        /// Act on several Runs without asking
        #[arg(long)]
        yes: bool,
        /// Print the results as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Refuse a Run's model calls at the metering proxy
    #[command(about = "Refuse a Run's model calls at the metering proxy")]
    Reject {
        /// A run id (or use --selector)
        target: Option<String>,
        /// Every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Show what would change; change nothing
        #[arg(long)]
        dry_run: bool,
        /// Act on several Runs without asking
        #[arg(long)]
        yes: bool,
        /// Print the results as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Show the host, the proxy, the Fleet, the Runs that need you and updates
    #[command(
        about = "Show the host, the proxy, the Fleet, the Runs that need you and updates",
        after_help = STATUS_AFTER_HELP
    )]
    Status {
        /// Print the status as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Follow the running host's events, one line each
    #[command(
        about = "Follow the running host's events, one line each",
        after_help = EVENTS_AFTER_HELP
    )]
    Events {
        /// Only events whose Run carries all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Only these event kinds (comma-separated: transition, budget_breach,
        /// usage_update, run, policy, ...)
        #[arg(long, value_name = "KIND,...")]
        kinds: Option<String>,
        /// Resume after this event's seq (the host replays what came after it)
        #[arg(long, value_name = "SEQ")]
        since: Option<u64>,
        /// Print one NDJSON record per event
        #[arg(long)]
        json: bool,
        /// Exit immediately on disconnect instead of attempting to reconnect
        #[arg(long)]
        no_reconnect: bool,
    },
    /// Watch the Fleet live: Runs, budgets, burn rate and events
    #[cfg(feature = "top")]
    #[command(
        about = "Watch the Fleet live: Runs, budgets, burn rate and events",
        after_help = TOP_AFTER_HELP
    )]
    Top {
        /// Only Runs carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// How many healthy Runs to read per page (default 200, at most
        /// 1000; 0 means the maximum); the Runs that need you are always
        /// read in full
        #[arg(long, value_name = "N")]
        limit: Option<u64>,
        /// Only read: turn every action key off, never start a host, and
        /// hide the agent log pane (for a wall screen or a screen share)
        #[arg(long)]
        read_only: bool,
        /// Capture the mouse: click selects, the wheel scrolls, a
        /// double-click opens (m toggles it)
        #[arg(long)]
        mouse: bool,
        /// Watch a remote Service Host at this URL (https, or http on
        /// loopback) instead of this state directory's own
        #[arg(long, value_name = "URL")]
        host: Option<String>,
        /// With --host: the secret holding the host's bearer token, resolved
        /// as serve resolves it (the environment, then secrets.toml)
        #[arg(long, value_name = "NAME", requires = "host")]
        bearer_secret: Option<String>,
        /// With --host: a PEM file of roots to trust for the host, tried
        /// after the built-in web roots (for a private CA)
        #[arg(long, value_name = "FILE", requires = "host")]
        ca_cert: Option<std::path::PathBuf>,
    },
    /// Say why an agent or Run is in its state, and what undoes it
    #[command(
        about = "Say why an agent or Run is in its state, and what undoes it",
        after_help = WHY_AFTER_HELP
    )]
    Why {
        /// An agent's name, a Run id, or the end of one
        #[arg(value_name = "AGENT|RUN")]
        target: String,
        /// Print the explanation as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Check the state directory, the host and the terminal
    #[command(
        about = "Check the state directory, the host and the terminal",
        after_help = DOCTOR_AFTER_HELP
    )]
    Doctor {
        /// Print the checks as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// List the Runs that need you, newest first
    #[command(
        about = "List the Runs that need you, newest first",
        after_help = PS_AFTER_HELP
    )]
    Ps {
        /// Only Runs carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// List every Run inside the ended-Run window, not just the
        /// exceptions
        #[arg(long)]
        all: bool,
        /// Page size (default 50, at most 1000; 0 means the maximum)
        #[arg(long, value_name = "N")]
        limit: Option<u64>,
        /// Continue after a previous page's cursor
        #[arg(long, value_name = "CURSOR")]
        cursor: Option<String>,
        /// Print the listing as one JSON document
        #[arg(long)]
        json: bool,
        /// Show every column, whatever the terminal's width
        #[arg(long)]
        wide: bool,
    },
    /// Internal: the Shim that owns one supervised process. Started by the
    /// Service Host, never by hand; its arguments and protocol (shim-rpc
    /// 1.0) are internal and versioned.
    #[command(hide = true)]
    Shim {
        /// The socket to listen on (given by the host)
        #[arg(long, value_name = "PATH")]
        listen: std::path::PathBuf,
        /// The SHA-256 of the connection secret, in hex (given by the host)
        #[arg(long, value_name = "HEX")]
        expect_secret_hash: String,
        /// The launch this Shim serves (given by the host)
        #[arg(long, value_name = "ID")]
        launch_id: String,
    },
    /// Serve a state directory as a long-running host
    #[command(
        about = "Serve a state directory as a long-running host",
        after_help = SERVE_AFTER_HELP
    )]
    Serve {
        /// Graceful stop window in seconds for the shutdown drain (default 30)
        #[arg(
            long,
            value_name = "SECS",
            value_parser = clap::value_parser!(u64).range(1..=86_400)
        )]
        stop_window: Option<u64>,
        /// The shared metering proxy's port (default 0 = the port recorded
        /// for this state directory, else an OS pick that is then recorded —
        /// one stable address across restarts), or an IP:PORT address. A
        /// bare port binds 127.0.0.1, and a loopback address binds that
        /// address alone. Beyond loopback only 0.0.0.0 or [::] (such as
        /// 0.0.0.0:8400) is accepted: it needs --proxy-tls-cert and
        /// --proxy-tls-key, and every call from another machine must carry
        /// a credential. A port already in use is surfaced, never a silent
        /// hop.
        #[arg(
            long,
            value_name = "PORT|IP:PORT",
            default_value = "0",
            value_parser = hekma_host::parse_metering_listen
        )]
        metering_listen: (Option<std::net::IpAddr>, u16),
        /// The metering proxy's PEM certificate chain, for a --metering-listen
        /// address beyond loopback (readable only by its owner)
        #[arg(long, value_name = "PEM", requires = "proxy_tls_key")]
        proxy_tls_cert: Option<String>,
        /// The PEM private key for --proxy-tls-cert (readable only by its
        /// owner)
        #[arg(long, value_name = "PEM", requires = "proxy_tls_cert")]
        proxy_tls_key: Option<String>,
        /// The host name clients on other machines use for the metering
        /// proxy, shown in its https:// URL (display only; a bare name or IP,
        /// no port). Without it no remote address is shown
        #[arg(
            long,
            value_name = "NAME",
            value_parser = hekma_host::normalize_proxy_public_host
        )]
        proxy_public_host: Option<String>,
        /// Send neither x-hekma-run-id nor x-hekma-labels to the model
        /// provider for this run only, whatever `hekma proxy set
        /// identity-headers` stored (identity headers are on by default)
        #[arg(long, conflicts_with = "identity_headers")]
        no_identity_headers: bool,
        /// Handoff Mode: on shutdown, agents running in their own Shim are
        /// released, not stopped, and the next host reconnects to them
        /// (overrides HEKMA_HANDOFF; off by default)
        #[arg(long, conflicts_with = "no_handoff")]
        handoff: bool,
        /// Stop every agent on shutdown, whatever HEKMA_HANDOFF says
        #[arg(long)]
        no_handoff: bool,
        /// Hand the running host for this state directory over to a fresh
        /// copy of this binary, in place (Unix). The metering proxy refuses
        /// no connection and agents in their own Shim keep running; every
        /// agent the host holds directly is stopped
        #[arg(long)]
        upgrade: bool,
        /// Internal: take over from the host that launched this one (an
        /// in-place upgrade), over its handoff channel
        #[arg(long, hide = true, value_name = "CHANNEL")]
        handoff_from: Option<std::path::PathBuf>,
        /// Send x-hekma-run-id and x-hekma-labels to the model provider for
        /// this run only, whatever `hekma proxy set identity-headers` stored
        #[arg(long)]
        identity_headers: bool,
        /// Host header values the metering proxy accepts besides 127.0.0.1,
        /// ::1 and localhost (comma-separated; any other Host is refused)
        #[arg(long, value_name = "NAME,...", value_delimiter = ',')]
        proxy_allowed_hosts: Vec<String>,
        /// Origin header values the metering proxy accepts (comma-separated
        /// origins such as https://app.example; by default a request with
        /// any Origin is refused, since browser pages send one)
        #[arg(long, value_name = "ORIGIN,...", value_delimiter = ',')]
        proxy_allowed_origins: Vec<String>,
        /// Serve this state directory instead of the resolved default
        /// (HEKMA_STATE_DIR, the legacy KTESIO_STATE_DIR, or the platform data dir)
        #[arg(long, value_name = "DIR")]
        state_dir: Option<String>,
        /// Expose the v0 Control API on this address (e.g. 127.0.0.1:8477).
        /// Default: off. Requires --bearer-secret (the API never serves
        /// unauthenticated).
        #[arg(
            long,
            value_name = "ADDR",
            value_parser = clap::value_parser!(std::net::SocketAddr),
            requires = "bearer_secret"
        )]
        listen: Option<std::net::SocketAddr>,
        /// The NAME of the bearer secret guarding the Control API — resolved
        /// once at startup from the environment (the NAME as the env var),
        /// then the state dir's secrets file. Requires --listen.
        #[arg(long, value_name = "NAME", requires = "listen")]
        bearer_secret: Option<String>,
        // The default lives in `serve::run` (`unwrap_or_default`): there is
        // no clap `default_value`, so exactly one site defaults and `None`
        // (no flag) stays distinguishable from an explicit `--log-capture full`.
        /// Log capture for every agent this host supervises: full (default)
        /// keeps all output; metadata keeps only sizes and hashes at rest; off
        /// captures nothing and disables usage reported in logs.
        #[arg(long, value_name = "MODE")]
        log_capture: Option<hekma_engine::LogCaptureMode>,
        /// OPT-IN OTLP telemetry export: POST otlp-metrics metric batches
        /// (v2 unless --otlp-exposition says v1) to this collector over
        /// OTLP/HTTP+JSON; an http:// or https:// URL. Default: off — no
        /// export task exists, no socket is dialed, nothing leaves the
        /// machine.
        #[arg(long, value_name = "URL")]
        otlp_endpoint: Option<String>,
        /// Headers for every OTLP POST, `name=value[,name=value...]`; a value
        /// may be a `secret:NAME` reference resolved at startup (unresolvable
        /// = a typed startup refusal; values never enter logs). Requires
        /// --otlp-endpoint.
        #[arg(long, value_name = "SPEC", requires = "otlp_endpoint")]
        otlp_headers: Option<String>,
        /// The export flush interval in whole seconds, 1..=3600 (default 10).
        /// Requires --otlp-endpoint (the exporter never half-exists — the
        /// same rule `--otlp-headers` carries, mirrored in
        /// `OtlpOptions::validate` for library callers).
        #[arg(
            long,
            value_name = "SECS",
            value_parser = clap::value_parser!(u64).range(1..=3_600),
            requires = "otlp_endpoint"
        )]
        otlp_flush_interval: Option<u64>,
        /// The OTLP exposition: v2 (the default) or v1 (deprecated; the
        /// Run-keyed series). Requires --otlp-endpoint
        #[arg(long, value_name = "v1|v2", requires = "otlp_endpoint")]
        otlp_exposition: Option<String>,
        /// Label keys exported as hekma.label.<key> attributes in v2
        /// (comma-separated, at most 8; none by default). Requires
        /// --otlp-endpoint
        #[arg(long, value_name = "KEY,...", requires = "otlp_endpoint")]
        otlp_label_keys: Option<String>,
        /// Each label key's distinct-value cap, 2..=10000 (default 200);
        /// further values fold into one overflow value. Requires
        /// --otlp-endpoint
        #[arg(long, value_name = "N", requires = "otlp_endpoint")]
        otlp_label_cardinality: Option<u64>,
        /// A PEM root certificate to trust for an https:// collector, beside
        /// the built-in public roots. Requires --otlp-endpoint
        #[arg(long, value_name = "PEM", requires = "otlp_endpoint")]
        otlp_ca_file: Option<String>,
        /// Optional bounded disk ring-spool directory (16 MiB cap) so undelivered
        /// OTLP batches survive collector outages and host restarts. Requires
        /// --otlp-endpoint
        #[arg(long, value_name = "DIR", requires = "otlp_endpoint")]
        otlp_spool_dir: Option<String>,
        /// Declarative `hekma.toml` fleet config reconciled idempotently at startup
        #[arg(long, value_name = "FILE")]
        config: Option<String>,
        /// Emit local OS desktop notifications on budget breaches, holds, and crash loops
        #[arg(long)]
        notify_desktop: bool,
        /// Require bearer authentication on `/healthz` and `/readyz` (default: unauthenticated)
        #[arg(long)]
        no_health_unauthenticated: bool,
        /// Secret NAME for a read-only Control API bearer token (requires --listen)
        #[arg(long, value_name = "NAME", requires = "listen")]
        ro_bearer_secret: Option<String>,
        /// Label-scoped read-only Control API bearer secret (`NAME=key=value[,...]`, repeatable)
        #[arg(
            long = "scoped-bearer-secret",
            value_name = "NAME=SELECTOR",
            requires = "listen"
        )]
        scoped_bearer_secrets: Vec<String>,
        /// Allowlisted browser Origin for Control API CORS headers (repeatable)
        #[arg(long = "cors-origin", value_name = "ORIGIN")]
        cors_origins: Vec<String>,
        /// Extra PEM root CA certificates trusted by the metering proxy's
        /// outbound HTTPS client beside the built-in public roots (for private
        /// or Tailscale HTTPS model gateways)
        #[arg(long, value_name = "PEM")]
        proxy_upstream_ca_file: Option<String>,
        /// Serve --listen over HTTPS with this PEM certificate chain (with
        /// --tls-key). Required for a non-loopback --listen.
        #[arg(long, value_name = "PEM", requires_all = ["tls_key", "listen"])]
        tls_cert: Option<String>,
        /// The PEM private key for --tls-cert.
        #[arg(long, value_name = "PEM", requires_all = ["tls_cert", "listen"])]
        tls_key: Option<String>,
        /// Internal: the background host a `hekma agent` command starts when
        /// no host serves the state directory (loopback only; exits when
        /// idle).
        #[arg(
            long,
            hide = true,
            conflicts_with_all = [
                "listen",
                "bearer_secret",
                "tls_cert",
                "tls_key",
                "proxy_tls_cert",
                "proxy_tls_key",
                "proxy_public_host"
            ]
        )]
        autostart: bool,
        /// Internal: the auto-started host's idle window in seconds (default
        /// 30).
        #[arg(
            long,
            hide = true,
            value_name = "SECS",
            requires = "autostart",
            value_parser = clap::value_parser!(u64).range(1..=86_400)
        )]
        idle_window: Option<u64>,
    },
    /// Reconcile a declarative `hekma.toml` fleet configuration idempotently
    Apply {
        /// Path to the declarative `hekma.toml` file
        #[arg(short = 'f', long = "file", value_name = "FILE")]
        file: std::path::PathBuf,
        /// Plan changes without modifying state
        #[arg(long)]
        dry_run: bool,
        /// Emit machine-readable JSON output
        #[arg(long)]
        json: bool,
        /// Override the state directory
        #[arg(long, value_name = "DIR")]
        state_dir: Option<String>,
    },
}

#[derive(Subcommand)]
enum RunCommands {
    /// Open a child Run under a Run or an agent's open Run
    Open {
        /// The parent: a run id, or an agent name (its open Run)
        #[arg(long, value_name = "RUN_ID|AGENT")]
        parent: String,
        /// A caller label, key=value (repeatable)
        #[arg(long = "label", value_name = "KEY=VALUE")]
        labels: Vec<String>,
        /// A per-run token ceiling over the child and its own children
        #[arg(long, value_name = "TOKENS")]
        token_budget: Option<u64>,
        /// A per-run dollar cap over the child and its own children ("3.00")
        #[arg(long, value_name = "DOLLARS")]
        dollar_cap: Option<String>,
        /// The Breach Action for the child's ceilings: warn, or pause, stop
        /// or block when its calls pass through the metering proxy
        #[arg(long, value_name = "ACTION")]
        breach_action: Option<String>,
        /// An id under which a retried open returns the same Run
        #[arg(long, value_name = "ID")]
        external_id: Option<String>,
        /// Issue the child's Run Key and refresh credential and print them
        /// (once — they are not stored and cannot be shown again)
        #[arg(long)]
        print_key: bool,
        /// Print the Run as JSON
        #[arg(long)]
        json: bool,
    },
    /// Close a child Run, or every child Run a Selector matches, with every
    /// Run beneath it
    #[command(after_help = SET_VERB_AFTER_HELP)]
    Close {
        /// The run id
        #[arg(value_name = "RUN_ID", required_unless_present = "selector")]
        run_id: Option<String>,
        /// Act on every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR", conflicts_with = "run_id")]
        selector: Option<String>,
        /// Show each Run's outcome and change nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before acting on several Runs
        #[arg(long)]
        yes: bool,
        /// Print the Run (or the results) as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show one Run
    Show {
        /// The run id
        run_id: String,
        /// Print the Run as JSON
        #[arg(long)]
        json: bool,
    },
    /// Submit a Run's confirmed usage (from the provider or the Host)
    #[command(after_help = RECONCILE_AFTER_HELP)]
    Reconcile {
        /// The run id
        run_id: String,
        /// Confirmed input tokens (the Run and its descendants)
        #[arg(long, value_name = "TOKENS")]
        input: u64,
        /// Confirmed output tokens (the Run and its descendants)
        #[arg(long, value_name = "TOKENS")]
        output: u64,
        /// Confirmed cached input tokens
        #[arg(long, value_name = "TOKENS")]
        cached: Option<u64>,
        /// Confirmed cost in dollars ("3.00")
        #[arg(long, value_name = "DOLLARS")]
        dollars: Option<String>,
        /// Who confirmed the figures: provider or host
        #[arg(long, value_name = "SOURCE", default_value = "host")]
        source: String,
        /// A reference that makes a retry safe (an invoice id); defaults to
        /// one built from the figures, source and note
        #[arg(long = "ref", value_name = "ID")]
        reference: Option<String>,
        /// A note kept with the submission
        #[arg(long, value_name = "TEXT")]
        note: Option<String>,
        /// Print the stored submission as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show or change how long ended Runs and per-call records are kept
    #[command(after_help = RETENTION_AFTER_HELP)]
    Retention {
        /// Keep ended Runs in full for this many days, then compact them (1-3650)
        #[arg(long, value_name = "DAYS", value_parser = clap::value_parser!(u32).range(1..=3650))]
        runs: Option<u32>,
        /// Keep per-call records for this many days, then delete their file (1-3650)
        #[arg(long, value_name = "DAYS", value_parser = clap::value_parser!(u32).range(1..=3650))]
        calls: Option<u32>,
        /// Print the settings as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show or change when quiet Runs go silent and end, and which Runs the sweep reads
    #[command(after_help = SWEEP_AFTER_HELP)]
    Sweep {
        /// Which Runs the inactivity pass reads
        #[arg(long, value_name = "SCOPE", value_parser = ["wire", "wire-and-children"])]
        scope: Option<String>,
        /// Mark a Run silent after this many idle seconds (5-2592000)
        #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=2_592_000))]
        idle_secs: Option<u64>,
        /// End a silent Run after this many seconds (5-2592000)
        #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=2_592_000))]
        silent_secs: Option<u64>,
        /// Print the settings as JSON
        #[arg(long)]
        json: bool,
    },
    /// List a Run's credentials: token ids, classes and states, never a key
    Keys {
        /// The run id
        run_id: String,
        /// Print the list as JSON
        #[arg(long)]
        json: bool,
    },
    /// Revoke a Run's credentials, and those issued under them
    RevokeKeys {
        /// The run id
        run_id: String,
        /// Revoke only the Run's own credentials, not those of the child
        /// Runs opened with them
        #[arg(long)]
        no_cascade: bool,
        /// Print what was revoked as JSON
        #[arg(long)]
        json: bool,
    },
}

/// The limit flags `hekma policy create` and `change` share.
#[derive(clap::Args, Clone, Debug, Default)]
struct PolicyLimitArgs {
    /// Per-run token ceiling
    #[arg(long, value_name = "N")]
    tokens_per_run: Option<u64>,
    /// Cumulative token ceiling (over the agent's life)
    #[arg(long, value_name = "N")]
    tokens_cumulative: Option<u64>,
    /// Per-run Cost Cap in dollars (an estimate from Rates you set)
    #[arg(long, value_name = "DOLLARS")]
    dollars_per_run: Option<String>,
    /// Cumulative Cost Cap in dollars (an estimate from Rates you set)
    #[arg(long, value_name = "DOLLARS")]
    dollars_cumulative: Option<String>,
    /// What a breach does: warn, pause, stop or block
    #[arg(long, value_name = "ACTION")]
    breach_action: Option<String>,
    /// The Scent-Check Mode for calls without a credential Hekma issued:
    /// off, shadow (serve and mark the Run) or enforce (refuse)
    #[arg(long, value_name = "MODE")]
    scent_check: Option<String>,
    /// Input price in dollars per 1M tokens
    #[arg(long, value_name = "DOLLARS")]
    rate_input: Option<String>,
    /// Output price in dollars per 1M tokens
    #[arg(long, value_name = "DOLLARS")]
    rate_output: Option<String>,
    /// Cached-input price in dollars per 1M tokens (defaults to the input price)
    #[arg(long, value_name = "DOLLARS")]
    rate_cached: Option<String>,
    /// Cache-write (creation) price in dollars per 1M tokens (optional tier)
    #[arg(long, value_name = "DOLLARS")]
    rate_cache_write: Option<String>,
    /// Reasoning/thinking output token price in dollars per 1M tokens (optional tier)
    #[arg(long, value_name = "DOLLARS")]
    rate_reasoning: Option<String>,
    /// Rolling UTC hourly token ceiling
    #[arg(long, value_name = "N")]
    tokens_hourly: Option<u64>,
    /// Rolling UTC daily token ceiling
    #[arg(long, value_name = "N")]
    tokens_daily: Option<u64>,
    /// Rolling UTC monthly token ceiling
    #[arg(long, value_name = "N")]
    tokens_monthly: Option<u64>,
    /// Rolling UTC hourly Cost Cap in dollars
    #[arg(long, value_name = "DOLLARS")]
    dollars_hourly: Option<String>,
    /// Rolling UTC daily Cost Cap in dollars
    #[arg(long, value_name = "DOLLARS")]
    dollars_daily: Option<String>,
    /// Rolling UTC monthly Cost Cap in dollars
    #[arg(long, value_name = "DOLLARS")]
    dollars_monthly: Option<String>,
    /// Cumulative token cap across all Runs sharing a Binding
    #[arg(long, value_name = "N")]
    binding_tokens_cumulative: Option<u64>,
    /// Cumulative Cost Cap in dollars across all Runs sharing a Binding
    #[arg(long, value_name = "DOLLARS")]
    binding_dollars_cumulative: Option<String>,
}

impl From<PolicyLimitArgs> for cli::policy::LimitFlags {
    fn from(args: PolicyLimitArgs) -> Self {
        Self {
            tokens_per_run: args.tokens_per_run,
            tokens_cumulative: args.tokens_cumulative,
            dollars_per_run: args.dollars_per_run,
            dollars_cumulative: args.dollars_cumulative,
            breach_action: args.breach_action,
            scent_check: args.scent_check,
            rate_input: args.rate_input,
            rate_output: args.rate_output,
            rate_cached: args.rate_cached,
            rate_cache_write: args.rate_cache_write,
            rate_reasoning: args.rate_reasoning,
            tokens_hourly: args.tokens_hourly,
            tokens_daily: args.tokens_daily,
            tokens_monthly: args.tokens_monthly,
            dollars_hourly: args.dollars_hourly,
            dollars_daily: args.dollars_daily,
            dollars_monthly: args.dollars_monthly,
            binding_tokens_cumulative: args.binding_tokens_cumulative,
            binding_dollars_cumulative: args.binding_dollars_cumulative,
        }
    }
}

// `list` carries every filter flag and `show` only an id; the enum lives
// once per invocation, so the size difference costs nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
enum CallsCommands {
    /// List per-call records, newest first
    List {
        /// Only this Run's calls (never its child Runs')
        #[arg(long, value_name = "RUN_ID")]
        run: Option<String>,
        /// Only calls that presented this Run Key (its 12-hex token id)
        #[arg(long, value_name = "TOKEN_ID")]
        token_id: Option<String>,
        /// Only calls with this outcome (completed, refused, upstream-error,
        /// client-disconnect, shutdown, crash, recovered)
        #[arg(long, value_name = "OUTCOME")]
        outcome: Option<String>,
        /// Only calls with this disposition (pass, block, hold, reroute,
        /// reject)
        #[arg(long, value_name = "DISPOSITION")]
        disposition: Option<String>,
        /// Only calls with this status class (2xx, 3xx, 4xx, 5xx, refused,
        /// transport-error)
        #[arg(long, value_name = "CLASS")]
        status_class: Option<String>,
        /// Only calls that named this model
        #[arg(long, value_name = "MODEL")]
        model: Option<String>,
        /// Only calls at this Control Depth (observed, wire, announced,
        /// supervised)
        #[arg(long, value_name = "DEPTH")]
        depth: Option<String>,
        /// Only calls made through this binding
        #[arg(long, value_name = "NAME")]
        binding: Option<String>,
        /// Only calls that started at or after this time (RFC 3339)
        #[arg(long, value_name = "TIME")]
        from: Option<String>,
        /// Only calls that started before this time (RFC 3339)
        #[arg(long, value_name = "TIME")]
        to: Option<String>,
        /// Only the calls that did not complete cleanly
        #[arg(long)]
        problems: bool,
        /// Page size (default 50, at most 1000; 0 means the maximum)
        #[arg(long, value_name = "N")]
        limit: Option<u64>,
        /// Continue after a previous page's cursor
        #[arg(long, value_name = "CURSOR")]
        cursor: Option<String>,
        /// Print the listing as one JSON document
        #[arg(long)]
        json: bool,
    },
    /// Show one per-call record
    Show {
        /// The call's id (call_ plus 26 characters)
        call_id: String,
        /// Print the record as JSON
        #[arg(long)]
        json: bool,
    },
    /// Sum the per-call records by model, Run, binding or day
    Summary {
        /// Group by model (the default), run, binding or day (UTC)
        #[arg(long, value_name = "model|run|binding|day")]
        by: Option<String>,
        /// Only calls that started at or after this time (RFC 3339)
        #[arg(long, value_name = "TIME")]
        from: Option<String>,
        /// Only calls that started before this time (RFC 3339)
        #[arg(long, value_name = "TIME")]
        to: Option<String>,
        /// Only this Run's calls (a Run id or the end of one)
        #[arg(long, value_name = "RUN_ID")]
        run: Option<String>,
        /// Only calls made through this binding
        #[arg(long, value_name = "NAME")]
        binding: Option<String>,
        /// Print the summary as one JSON document
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum BindingCommands {
    /// List every binding by name
    List {
        /// Continue after a previous page's last name
        #[arg(long, value_name = "NAME")]
        after: Option<String>,
        /// Page size (default 100, at most 256)
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        /// Print the bindings as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show one binding, its client base URL included
    Show {
        /// The binding's name
        name: String,
        /// Print the binding as JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a binding: calls on a path prefix forward to an upstream
    Create {
        /// The binding's name (lowercase letters, digits, - and _)
        name: String,
        /// The path prefix its calls arrive on (/ plus segments; / alone is
        /// the catch-all)
        #[arg(long, value_name = "PREFIX")]
        prefix: String,
        /// The upstream base URL they forward to (http:// or https://)
        #[arg(long, value_name = "URL")]
        upstream: String,
        /// A label its Runs carry (key=value; repeatable)
        #[arg(long, value_name = "K=V")]
        label: Vec<String>,
        /// A custodied key, a secret:NAME reference Hekma resolves and holds;
        /// a call on the binding that presents a Run Key or the binding's
        /// proxy-access credential carries it in place of the client's own
        #[arg(long, value_name = "REF")]
        custodied_key: Option<String>,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Change a binding's prefix, upstream, labels or custodied key
    Set {
        /// The binding's name
        name: String,
        /// The new path prefix
        #[arg(long, value_name = "PREFIX")]
        prefix: Option<String>,
        /// The new upstream base URL
        #[arg(long, value_name = "URL")]
        upstream: Option<String>,
        /// A label its Runs carry (key=value; repeatable; the whole set)
        #[arg(long, value_name = "K=V")]
        label: Vec<String>,
        /// Remove every label
        #[arg(long)]
        clear_labels: bool,
        /// The new custodied-key reference
        #[arg(long, value_name = "REF", conflicts_with = "clear_custodied_key")]
        custodied_key: Option<String>,
        /// Remove the custodied-key reference
        #[arg(long)]
        clear_custodied_key: bool,
        /// Whether this binding's calls carry the identity headers: on, off,
        /// or inherit (follow the proxy setting)
        #[arg(long, value_name = "on|off|inherit", value_parser = ["on", "off", "inherit"])]
        identity_headers: Option<String>,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Delete a binding (its own, split and announced Runs end with cause
    /// binding-removed, and every Run beneath them ends too)
    Delete {
        /// The binding's name
        name: String,
    },
    /// Manage a binding's reroute routes
    Route {
        #[command(subcommand)]
        command: BindingRouteCommands,
    },
    /// Manage a binding's announce and proxy-access credentials
    Credential {
        #[command(subcommand)]
        command: BindingCredentialCommands,
    },
}

#[derive(Subcommand)]
enum ProxyCommands {
    /// Show the proxy's address and whether forwarded calls carry the
    /// identity headers (reads only; starts nothing)
    Show {
        /// Print the settings as JSON
        #[arg(long)]
        json: bool,
    },
    /// Change a setting; it applies to the next forwarded call
    Set {
        /// The setting: identity-headers (x-hekma-run-id and x-hekma-labels
        /// on forwarded calls)
        #[arg(value_parser = ["identity-headers"])]
        setting: String,
        /// on or off
        #[arg(value_parser = ["on", "off"])]
        value: String,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum BindingRouteCommands {
    /// Add or replace one reroute route (a Run's calls go to it with
    /// `hekma reroute`)
    Add {
        /// The binding's name
        name: String,
        /// The route's name
        route: String,
        /// The upstream base URL the route forwards to
        #[arg(long, value_name = "URL")]
        upstream: String,
        /// A custodied key stored as a secret:NAME reference
        #[arg(long, value_name = "REF")]
        custodied_key: Option<String>,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Remove one reroute route
    Remove {
        /// The binding's name
        name: String,
        /// The route's name
        route: String,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum BindingCredentialCommands {
    /// Issue a binding credential (shown once; rotates the previous one)
    Issue {
        /// The binding's name
        name: String,
        /// The credential class: announce or proxy-access
        #[arg(long, value_name = "CLASS")]
        class: String,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Revoke a binding's active credential of a class
    Revoke {
        /// The binding's name
        name: String,
        /// The credential class: announce or proxy-access
        #[arg(long, value_name = "CLASS")]
        class: String,
    },
    /// List a binding's credentials (token ids and states only)
    List {
        /// The binding's name
        name: String,
        /// Print the credentials as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum PolicyCommands {
    /// List every Policy, the default Policy included
    List {
        /// Print the Policies as JSON
        #[arg(long)]
        json: bool,
    },
    /// Show one Policy
    Show {
        /// The Policy's name
        name: String,
        /// Print the Policy as JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a Policy for the Runs a Selector matches by bound label
    Create {
        /// The Policy's name (lowercase letters, digits, - and _)
        name: String,
        /// The bound labels of the Runs it governs (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: String,
        #[command(flatten)]
        limits: PolicyLimitArgs,
        /// Show what it would match and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before a write that breaches a Run at once
        #[arg(long)]
        yes: bool,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Change a Policy, the default Policy included
    Change {
        /// The Policy's name (`default` for the default Policy)
        name: String,
        /// A new Selector (not on the default Policy)
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        #[command(flatten)]
        limits: PolicyLimitArgs,
        /// Limits to clear: tokens-per-run, tokens-cumulative, dollars-per-run,
        /// dollars-cumulative, breach-action, rate, or rate:<model>
        #[arg(long, value_name = "LIMIT", value_delimiter = ',')]
        clear: Vec<String>,
        /// On the default Policy: the model the --rate-* flags price
        #[arg(long, value_name = "MODEL")]
        rate_for: Option<String>,
        /// Show what it would change and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before a write that breaches a Run at once
        #[arg(long)]
        yes: bool,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Delete a Policy (the default Policy cannot be deleted)
    Delete {
        /// The Policy's name
        name: String,
        /// Show what it would re-resolve and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before a delete that breaches a Run at once
        #[arg(long)]
        yes: bool,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Opt-in load of the versioned built-in model pricing catalog into a Policy
    LoadCatalog {
        /// The Policy's name (typically `default`)
        name: String,
        /// The catalog to load (`builtin`)
        catalog: String,
        /// Overwrite existing operator-configured model rates
        #[arg(long)]
        overwrite: bool,
        /// Preview what would be added/updated/skipped without writing
        #[arg(long)]
        dry_run: bool,
        /// Print the outcome as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum LabelCommands {
    /// Bind labels on a Run, an agent's open Run, or every Run a Selector matches
    Set {
        /// The target (a run id or an agent, unless --selector is given),
        /// then the labels as key=value
        #[arg(value_name = "TARGET|KEY=VALUE", required = true)]
        args: Vec<String>,
        /// Act on every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Show each Run's change and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before acting on several Runs
        #[arg(long)]
        yes: bool,
        /// Print the results as JSON
        #[arg(long)]
        json: bool,
    },
    /// Unbind labels set with `hekma label set`
    Remove {
        /// The target (a run id or an agent, unless --selector is given),
        /// then the label keys
        #[arg(value_name = "TARGET|KEY", required = true)]
        args: Vec<String>,
        /// Act on every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR")]
        selector: Option<String>,
        /// Show each Run's change and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before acting on several Runs
        #[arg(long)]
        yes: bool,
        /// Print the results as JSON
        #[arg(long)]
        json: bool,
    },
}

/// The Selector flags the set-taking lifecycle verbs share.
#[derive(clap::Args, Clone, Debug, Default)]
struct SetFlags {
    /// Act on every open Run carrying all these labels (key=value[,key=value...])
    #[arg(long, value_name = "SELECTOR", conflicts_with = "name")]
    selector: Option<String>,
    /// Show each Run's outcome and change nothing
    #[arg(long)]
    dry_run: bool,
    /// Do not ask before acting on several Runs
    #[arg(long)]
    yes: bool,
    /// Print the results as JSON
    #[arg(long)]
    json: bool,
}

#[derive(Subcommand)]
enum BudgetCommands {
    /// Show a Run's limits: each ceiling and where it comes from, usage, headroom and latches
    Show {
        /// A run id or an agent (its open Run); without one, every Run is listed
        #[arg(value_name = "TARGET")]
        target: Option<String>,
        /// Show every Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR", conflicts_with = "target")]
        selector: Option<String>,
        /// How many Runs to show per page when listing (default 50, at most 1000)
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
        /// Continue a listing where a previous page stopped (the cursor it printed)
        #[arg(long, value_name = "CURSOR")]
        cursor: Option<String>,
        /// Print the limits as JSON
        #[arg(long)]
        json: bool,
    },
    /// Set or clear limits on a Run, an agent's open Run, or every Run a Selector matches
    Set {
        /// A run id or an agent (its open Run), unless --selector is given
        #[arg(value_name = "TARGET", required_unless_present = "selector")]
        target: Option<String>,
        /// Act on every open Run carrying all these labels (key=value[,key=value...])
        #[arg(long, value_name = "SELECTOR", conflicts_with = "target")]
        selector: Option<String>,
        /// Per-run token ceiling
        #[arg(long, value_name = "N")]
        tokens_per_run: Option<u64>,
        /// Cumulative token ceiling (the agent's own Run only)
        #[arg(long, value_name = "N")]
        tokens_cumulative: Option<u64>,
        /// Per-run dollar cap ("3.00")
        #[arg(long, value_name = "DOLLARS")]
        dollars_per_run: Option<String>,
        /// Cumulative dollar cap ("3.00"; the agent's own Run only)
        #[arg(long, value_name = "DOLLARS")]
        dollars_cumulative: Option<String>,
        /// The Breach Action: warn, pause, stop or block
        #[arg(long, value_name = "ACTION")]
        breach_action: Option<String>,
        /// Clear limits set on the Run (tokens-per-run, tokens-cumulative,
        /// dollars-per-run, dollars-cumulative, breach-action; comma-separated
        /// or repeated)
        #[arg(long, value_name = "LIMIT")]
        clear: Vec<String>,
        /// Show each Run's change and write nothing
        #[arg(long)]
        dry_run: bool,
        /// Do not ask before acting on several Runs, or before a change that breaches a Run at once
        #[arg(long)]
        yes: bool,
        /// Print the results as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum AgentCommands {
    /// Register a new Agent Instance under a unique name
    #[command(
        after_help = REGISTER_AFTER_HELP,
        group = clap::ArgGroup::new("adapter")
            .args(["kind", "command", "manifest"])
            .required(true)
            .multiple(true)
    )]
    Register {
        /// Fleet-unique instance name (`^[a-z0-9][a-z0-9_-]*$`)
        name: String,
        /// Built-in kind: acp, claude, hermes or mock (see below). Not needed with
        /// --command, which means acp
        #[arg(long, conflicts_with = "manifest")]
        kind: Option<String>,
        /// The agent's executable, for the acp kind (sets acp.command)
        #[arg(long, value_name = "EXECUTABLE", conflicts_with = "manifest")]
        command: Option<String>,
        /// Its arguments as one quoted text, split at spaces: --args "acp --pure"
        /// (sets acp.args)
        #[arg(
            long,
            value_name = "ARGS",
            requires = "command",
            allow_hyphen_values = true
        )]
        args: Option<String>,
        /// Path to a manifest adapter directory (or adapter.toml file).
        /// Mutually exclusive with --kind and --command.
        #[arg(long)]
        manifest: Option<String>,
        /// Working directory for the agent (sets `cwd`; defaults to the Agent
        /// Home when omitted)
        #[arg(long, value_name = "DIR")]
        cwd: Option<String>,
        /// A config key to set with the registration, as `hekma agent config
        /// set` would (repeatable)
        #[arg(long = "set", value_name = "KEY=VALUE", value_parser = cli::agent::parse_setting)]
        settings: Vec<(String, String)>,
        /// Print the result as one versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// List the kinds and agents `register` accepts, and which are on PATH
    Kinds {
        /// Print the lists as one versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// Remove an Agent Instance from the Fleet
    Remove {
        /// Name of the Agent Instance to remove
        name: String,
        /// Delete the Agent Home directory as well
        #[arg(long, conflicts_with = "retain")]
        delete: bool,
        /// Keep the Agent Home directory on disk (default)
        #[arg(long)]
        retain: bool,
        /// Remove even if the instance is running
        #[arg(long)]
        force: bool,
        /// Print the result as one versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// Start a registered Agent Instance
    Start {
        /// Name of the Agent Instance to start
        name: String,
        /// Detach the agent from the local Service Host's lifetime: it keeps
        /// running if the host crashes or is killed (every start already
        /// outlives this command). A normal host stop (SIGTERM, SIGINT)
        /// stops it like any other agent, unless it runs in its own Shim
        /// with Handoff Mode on; an in-place upgrade stops it unless it
        /// runs in its own Shim. Supervised while the host runs; after a crash the next host
        /// re-adopts it, and until then there is no crash detection, no
        /// budget enforcement and no event delivery. Refused
        /// for engine-observed instances (the metering proxy they call lives
        /// in the host).
        #[arg(long)]
        detach: bool,
        /// Once it runs, follow its output as `hekma agent logs <name>
        /// --follow` does
        #[arg(long, short = 'f', conflicts_with_all = ["json", "open"])]
        follow: bool,
        /// Once it runs, open the agent's own interactive app on the same
        /// session with its model calls still routed through Hekma (currently
        /// supports opencode). Needs a terminal; not with --detach, --follow
        /// or --json.
        #[arg(long, conflicts_with_all = ["detach", "follow", "json"])]
        open: bool,
        /// Working directory for this agent (updates `cwd` before starting)
        #[arg(long, value_name = "DIR")]
        cwd: Option<String>,
        /// Print the result as one versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// Stop a running Agent Instance (graceful, then forced after the window)
    #[command(after_help = SET_VERB_AFTER_HELP)]
    Stop {
        /// The Agent Instance to stop, or a run id (its agent's Run)
        #[arg(value_name = "TARGET", required_unless_present = "selector")]
        name: Option<String>,
        #[command(flatten)]
        set: SetFlags,
        /// Graceful-shutdown window in seconds before a forced kill (default
        /// 30; served within 1 to 86400)
        #[arg(long)]
        timeout: Option<u64>,
    },
    /// Pause a running Agent Instance
    ///
    /// Honest per OS: a guaranteed pause suspends the process, a best-effort
    /// one proceeds cooperatively and says so, and an unsupported one is
    /// refused quoting the Capability Declaration.
    #[command(after_help = SET_VERB_AFTER_HELP)]
    Pause {
        /// The Agent Instance to pause, or a run id (its agent's Run)
        #[arg(value_name = "TARGET", required_unless_present = "selector")]
        name: Option<String>,
        #[command(flatten)]
        set: SetFlags,
    },
    /// Resume a paused Agent Instance
    #[command(after_help = SET_VERB_AFTER_HELP)]
    Resume {
        /// The Agent Instance to resume, or a run id (its agent's Run)
        #[arg(value_name = "TARGET", required_unless_present = "selector")]
        name: Option<String>,
        #[command(flatten)]
        set: SetFlags,
    },
    /// Pause a running Agent Instance, wait for it to go idle, then stop it
    ///
    /// Pauses it via its adapter's declared `[lifecycle.pause]` COMMAND
    /// (cooperative — no OS signal), waits — bounded — for the declared idle
    /// signal, then stops it. A drain that outlives its bound STILL stops (the
    /// outcome is reported honestly).
    #[command(after_help = SET_VERB_AFTER_HELP)]
    Drain {
        /// The Agent Instance to drain, or a run id (its agent's Run)
        #[arg(value_name = "TARGET", required_unless_present = "selector")]
        name: Option<String>,
        #[command(flatten)]
        set: SetFlags,
        /// Drain bound in milliseconds (1..=600000). Overrides the manifest's
        /// `[drain].timeout_ms`; when both are absent the engine default
        /// (30s) applies.
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..=600_000))]
        timeout_ms: Option<u64>,
    },
    /// Send text input to a running Agent Instance's native input channel
    ///
    /// Flags go before the text: hekma agent send <name> --json <text>. After
    /// the name, text that looks like a flag, such as "-5 degrees" or
    /// "--help", is sent as input; put -- before the text to send any text as
    /// it is. hekma agent send --help, with --help straight after send, shows
    /// this help.
    // `--help`/`-h` are disabled on this subcommand and `text` accepts
    // leading-hyphen values, so a payload that looks like a flag is delivered
    // literally. Intercepting it as help would print help and exit 0 without
    // sending anything, and a caller checking only the exit code would wrongly
    // believe the send succeeded. Only `--help` (or `-h`) straight after
    // `send`, where no text can be yet, is help (`send_help_args`).
    #[command(disable_help_flag = true)]
    Send {
        /// Name of the Agent Instance to send input to
        name: String,
        /// Print the result as one versioned JSON document (before the text)
        #[arg(long)]
        json: bool,
        /// The text to send (a trailing newline is added if missing). A value
        /// that starts with - or --, such as "-5 degrees", is sent as is, but
        /// --json, --color and --color=... are flags: send them after --.
        #[arg(allow_hyphen_values = true)]
        text: String,
    },
    /// Read an Agent Instance's retained output, optionally following live output
    Logs {
        /// Name of the Agent Instance to read logs for
        name: String,
        /// After the one-shot dump, keep polling and print new lines as they
        /// arrive; exits cleanly (with a note) once the instance stops or pauses
        #[arg(long, short = 'f')]
        follow: bool,
        /// Print each captured line as one versioned JSON object per line
        /// (NDJSON), with the same shape with or without --follow. Notes and
        /// diagnostics go to stderr.
        #[arg(long)]
        json: bool,
        /// Print only the last N lines of the retained output (with
        /// --follow, the live lines after them all print)
        #[arg(long, value_name = "N")]
        tail: Option<usize>,
        /// Print one stream only: the agent's stdout (out), its stderr (err)
        /// or the engine's lines about it (engine)
        #[arg(long, value_enum, value_name = "STREAM")]
        stream: Option<cli::agent::LogStreamArg>,
        /// Print raw protocol lines verbatim without human-readable ACP/Claude decoding
        #[arg(long)]
        raw: bool,
    },
    /// Interactive turn-by-turn chat REPL with a running agent
    Chat {
        /// Name of the running Agent Instance to chat with
        name: String,
    },
    /// List pending interactive ACP tool-permission approvals
    Approvals {
        /// Filter approvals to one Agent Instance
        #[arg(long)]
        instance: Option<String>,
        /// Emit approvals as a versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// Allow or deny a pending interactive ACP tool-permission approval
    #[command(group = clap::ArgGroup::new("decision").args(["allow", "deny"]).required(true))]
    Approve {
        /// Pending approval ID (from `hekma agent approvals`)
        id: String,
        /// Allow the requested tool call
        #[arg(long, conflicts_with = "deny")]
        allow: bool,
        /// Deny the requested tool call
        #[arg(long, conflicts_with = "allow")]
        deny: bool,
        /// Prefer the agent's `allow_always` / `reject_always` option when offered
        #[arg(long)]
        always: bool,
        /// Emit the decision as a versioned JSON document
        #[arg(long)]
        json: bool,
    },
    /// Report token totals and estimated cost, for one agent or the Fleet
    ///
    /// Reads the Usage Ledger's token totals (and the dollar cost derived from
    /// them) for one instance, or the Fleet-wide totals when no name is given.
    Usage {
        /// Optional Agent Instance name; omitted reports the Fleet-wide totals
        name: Option<String>,
        /// Only the usage recorded since this period: a duration back from
        /// now (30m, 24h, 7d, 2w) or an RFC 3339 time; needs a name
        #[arg(long, value_name = "PERIOD")]
        since: Option<String>,
        /// Emit the usage snapshot as a machine-readable JSON document
        #[arg(long)]
        json: bool,
    },
    /// List every Agent Instance in the Fleet
    #[command(after_help = cli::agent::METERING_HELP)]
    List {
        /// Emit the Fleet as a machine-readable JSON document
        #[arg(long)]
        json: bool,
        /// Show every column, whatever the terminal's width
        #[arg(long)]
        wide: bool,
    },
    /// Show an Agent Instance's effective per-OS Capability Declaration
    Show {
        /// Name of the Agent Instance to inspect
        name: String,
        /// Emit the instance's runtime status as a machine-readable JSON document
        #[arg(long)]
        json: bool,
    },
    /// Get or set an Agent Instance's unified config (layered)
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    /// Attach or detach an Agent Instance's Memory Backing
    Memory {
        #[command(subcommand)]
        command: MemoryCommands,
    },
    /// Print the governance conformance vectors
    ///
    /// The versioned, SHA-256-checksummed decision artifact a Host pins to
    /// prove its external guard matches the engine's budget/cost rules.
    GovernanceVectors {
        /// Emit the raw artifact bytes verbatim (byte-identical to the
        /// released `vectors-v1.json` — the pin target for a checksum match)
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum MemoryCommands {
    /// Attach a Memory Backing to an Agent Instance (requires a terminal state —
    /// no hot-swap). `filesystem` creates the managed directory inside the Agent
    /// Home; `native` records the delegation (Hekma guarantees only Agent Home
    /// persistence) and creates nothing.
    Attach {
        /// Name of the Agent Instance
        name: String,
        /// The Memory Backing kind to attach (accepted: filesystem, native)
        #[arg(long)]
        kind: String,
        /// Emit the attachment as a machine-readable JSON document
        #[arg(long)]
        json: bool,
    },
    /// Detach an Agent Instance's Memory Backing (metadata only: the managed
    /// directory and its contents remain on disk; requires a terminal state)
    Detach {
        /// Name of the Agent Instance
        name: String,
        /// Emit the detachment as a machine-readable JSON document
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Set a config key on the Agent Instance layer (validated at write time)
    Set {
        /// Name of the Agent Instance
        name: String,
        /// Config key (a known unified key, or an `agent.*` pass-through key)
        key: String,
        /// Value to set, stored as given. A `secret:NAME` value stores the
        /// reference; the secret is resolved at start and masked when read. A
        /// value that starts with - or --, such as -x, is taken as the value,
        /// so a -- separator is optional, except for --color and --color=...,
        /// which are the global flag: set them after --.
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Get an Agent Instance's effective (resolved) config value(s) with per-value source
    Get {
        /// Name of the Agent Instance
        name: String,
        /// Optional config key; omitted prints the whole effective config
        key: Option<String>,
        /// Emit the effective config (value + source layer per leaf) as JSON
        #[arg(long)]
        json: bool,
        /// Reveal secret values unmasked (the only way to print them). Without
        /// it, `secret:` values are masked in both the table and --json.
        /// Never un-masks the persisted snapshot, logs, or events. Secrets are
        /// resolved again at read time (env, then the secrets file), so a
        /// revealed value may differ from what a running instance resolved at
        /// its start.
        #[arg(long)]
        reveal: bool,
    },
}

/// Run one CLI invocation: parse args, maybe emit the passive update
/// notice, dispatch the subcommand. Shared by BOTH shipped binaries
/// (`hekma`, the primary name, and `hkm`, the short alias) — they are
/// the same program, so there is exactly one CLI implementation.
#[cfg(not(tarpaulin_include))]
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    // clap prints its usage errors and `--help` while parsing, before the
    // parsed `--color` exists: decide from a pre-scan of argv first.
    let early = ColorChoice::detect(ui::color::scan_color_flag(&args));
    early.apply();
    let cli = parse_cli(&args, early).unwrap_or_else(|err| err.exit());
    // The parsed flag is the authority; the pre-scan only stood in for it
    // while clap could still print. Decided once, before any other output.
    let colour = ColorChoice::detect(cli.color);
    colour.apply();
    // A `HEKMA_THEME` that names no theme is said once, not silently ignored.
    if let Some(note) = ui::palette::rejected_theme_note() {
        ui::note(note);
    }

    if should_check_for_updates(&cli.command) {
        if let Some(notice) = update_check::maybe_notice() {
            ui::update_notice(&notice.current_version, &notice.latest_version);
        }
    }

    match cli.command {
        Some(Commands::SelfUpdate { no_restart }) => cli::self_update::run(no_restart),
        // Story 24-1: the Shim (internal). It touches no state.db; a bad
        // argument is a usage refusal.
        Some(Commands::Shim {
            listen,
            expect_secret_hash,
            launch_id: _,
        }) => hekma_engine::shim::run(&listen, &expect_secret_hash)
            .map(|_| ())
            .map_err(|message| {
                Box::new(crate::error::ServeOptionsInvalid {
                    message: format!(
                        "{message} (hekma shim is internal: the Service Host starts it)"
                    ),
                    ..Default::default()
                }) as Box<dyn std::error::Error>
            }),
        Some(Commands::Serve {
            stop_window,
            metering_listen,
            proxy_tls_cert,
            proxy_tls_key,
            proxy_public_host,
            no_identity_headers,
            handoff,
            no_handoff,
            upgrade,
            handoff_from,
            identity_headers,
            proxy_allowed_hosts,
            proxy_allowed_origins,
            state_dir,
            listen,
            bearer_secret,
            log_capture,
            otlp_endpoint,
            otlp_headers,
            otlp_flush_interval,
            otlp_exposition,
            otlp_label_keys,
            otlp_label_cardinality,
            otlp_ca_file,
            otlp_spool_dir,
            config,
            notify_desktop,
            no_health_unauthenticated,
            ro_bearer_secret,
            scoped_bearer_secrets,
            cors_origins,
            proxy_upstream_ca_file,
            tls_cert,
            tls_key,
            autostart,
            idle_window,
        }) => cli::serve::run(cli::serve::ServeFlags {
            stop_window,
            metering_listen,
            proxy_tls_cert,
            proxy_tls_key,
            proxy_public_host,
            proxy_upstream_ca_file,
            no_identity_headers,
            handoff: match (handoff, no_handoff) {
                (true, _) => Some(true),
                (_, true) => Some(false),
                _ => None,
            },
            handoff_from,
            upgrade,
            identity_headers,
            proxy_allowed_hosts,
            proxy_allowed_origins,
            state_dir,
            listen,
            bearer_secret,
            // Review finding 19: the flag passes through as an Option —
            // `serve::run`'s single `unwrap_or_default` is THE defaulting
            // site (no clap `default_value` duplicates it).
            log_capture,
            otlp_endpoint,
            otlp_headers,
            otlp_flush_interval,
            otlp_exposition,
            otlp_label_keys,
            otlp_label_cardinality,
            otlp_ca_file,
            otlp_spool_dir,
            tls_cert,
            tls_key,
            autostart,
            idle_window,
            config,
            notify_desktop,
            no_health_unauthenticated,
            ro_bearer_secret,
            scoped_bearer_secrets,
            cors_origins,
        }),
        Some(Commands::Apply {
            file,
            dry_run,
            json,
            state_dir,
        }) => cli::apply::run(file, dry_run, json, state_dir),
        Some(Commands::Agent { command }) => match command {
            AgentCommands::Register {
                name,
                kind,
                command,
                args,
                manifest,
                cwd,
                settings,
                json,
            } => {
                let adapter =
                    cli::agent::AdapterArg::from_flags(kind, manifest, command.as_deref())?;
                cli::agent::register(
                    &name,
                    &adapter,
                    command.as_deref(),
                    args.as_deref(),
                    cwd.as_deref(),
                    &settings,
                    json,
                )
            }
            AgentCommands::Kinds { json } => cli::kinds::run(json),
            AgentCommands::Remove {
                name,
                delete,
                retain,
                force,
                json,
            } => cli::agent::remove(
                &name,
                cli::agent::DispositionArg::from_flags(delete, retain),
                force,
                json,
            ),
            AgentCommands::Start {
                name,
                detach,
                follow,
                open,
                cwd,
                json,
            } => cli::agent::start(&name, detach, follow, open, cwd.as_deref(), json),
            AgentCommands::Stop { name, set, timeout } => cli::lifecycle::run(
                hekma_engine::RunLifecycleVerb::Stop,
                lifecycle_args(name, set, timeout, None),
            ),
            AgentCommands::Pause { name, set } => cli::lifecycle::run(
                hekma_engine::RunLifecycleVerb::Pause,
                lifecycle_args(name, set, None, None),
            ),
            AgentCommands::Resume { name, set } => cli::lifecycle::run(
                hekma_engine::RunLifecycleVerb::Resume,
                lifecycle_args(name, set, None, None),
            ),
            AgentCommands::Drain {
                name,
                set,
                timeout_ms,
            } => cli::lifecycle::run(
                hekma_engine::RunLifecycleVerb::Drain,
                lifecycle_args(name, set, None, timeout_ms),
            ),
            AgentCommands::Send { name, json, text } => cli::agent::send(&name, &text, json),
            AgentCommands::Logs {
                name,
                follow,
                json,
                tail,
                stream,
                raw,
            } => cli::agent::logs(
                &name,
                cli::agent::LogsArgs {
                    follow,
                    json,
                    tail,
                    stream,
                    raw,
                },
            ),
            AgentCommands::Chat { name } => cli::chat::chat(&name),
            AgentCommands::Approvals { instance, json } => {
                cli::chat::approvals(instance.as_deref(), json)
            }
            AgentCommands::Approve {
                id,
                allow,
                deny: _,
                always,
                json,
            } => cli::chat::approve(&id, allow, always, json),
            AgentCommands::Usage {
                name,
                since: Some(since),
                json,
            } => cli::usage_period::run(name.as_deref(), &since, json),
            AgentCommands::Usage {
                name,
                since: None,
                json,
            } => cli::agent::usage(name.as_deref(), json),
            AgentCommands::List { json, wide } => cli::agent::list(json, wide),
            AgentCommands::Show { name, json } => cli::agent::show(&name, json),
            AgentCommands::Config { command } => match command {
                ConfigCommands::Set { name, key, value } => {
                    cli::agent::config_set(&name, &key, &value)
                }
                ConfigCommands::Get {
                    name,
                    key,
                    json,
                    reveal,
                } => cli::agent::config_get(&name, key.as_deref(), json, reveal),
            },
            AgentCommands::Memory { command } => match command {
                MemoryCommands::Attach { name, kind, json } => {
                    cli::agent::memory_attach(&name, &kind, json)
                }
                MemoryCommands::Detach { name, json } => cli::agent::memory_detach(&name, json),
            },
            AgentCommands::GovernanceVectors { json } => cli::agent::governance_vectors(json),
        },
        Some(Commands::Run { command }) => match command {
            RunCommands::Open {
                parent,
                labels,
                token_budget,
                dollar_cap,
                breach_action,
                external_id,
                print_key,
                json,
            } => cli::run::open(cli::run::OpenArgs {
                parent,
                labels,
                token_budget,
                dollar_cap,
                breach_action,
                external_id,
                print_key,
                json,
            }),
            RunCommands::Close {
                run_id,
                selector,
                dry_run,
                yes,
                json,
            } => cli::lifecycle::close(cli::lifecycle::LifecycleArgs {
                target: run_id,
                selector,
                dry_run,
                yes,
                json,
                timeout_secs: None,
                timeout_ms: None,
            }),
            RunCommands::Show { run_id, json } => cli::run::show(&run_id, json),
            RunCommands::Reconcile {
                run_id,
                input,
                output,
                cached,
                dollars,
                source,
                reference,
                note,
                json,
            } => cli::run::reconcile(cli::run::ReconcileArgs {
                run_id,
                input,
                output,
                cached,
                dollars,
                source,
                reference,
                note,
                json,
            }),
            RunCommands::Retention { runs, calls, json } => cli::run::retention(runs, calls, json),
            RunCommands::Sweep {
                scope,
                idle_secs,
                silent_secs,
                json,
            } => cli::run::sweep(scope, idle_secs, silent_secs, json),
            RunCommands::Keys { run_id, json } => cli::run::keys(&run_id, json),
            RunCommands::RevokeKeys {
                run_id,
                no_cascade,
                json,
            } => cli::run::revoke_keys(&run_id, !no_cascade, json),
        },
        Some(Commands::Calls { command }) => match command {
            CallsCommands::List {
                run,
                token_id,
                outcome,
                disposition,
                status_class,
                model,
                depth,
                binding,
                from,
                to,
                problems,
                limit,
                cursor,
                json,
            } => cli::calls::list(cli::calls::ListArgs {
                run,
                token_id,
                outcome,
                disposition,
                status_class,
                model,
                depth,
                binding,
                from,
                to,
                problems,
                limit,
                cursor,
                json,
            }),
            CallsCommands::Show { call_id, json } => cli::calls::show(&call_id, json),
            CallsCommands::Summary {
                by,
                from,
                to,
                run,
                binding,
                json,
            } => cli::calls::summary(cli::calls::SummaryArgs {
                by,
                from,
                to,
                run,
                binding,
                json,
            }),
        },
        Some(Commands::Proxy { command }) => match command {
            ProxyCommands::Show { json } => cli::proxy::show(json),
            ProxyCommands::Set { value, json, .. } => cli::proxy::set(value == "on", json),
        },
        Some(Commands::Binding { command }) => match command {
            BindingCommands::List { after, limit, json } => {
                cli::binding::list(after, limit.unwrap_or(100), json)
            }
            BindingCommands::Show { name, json } => cli::binding::show(&name, json),
            BindingCommands::Create {
                name,
                prefix,
                upstream,
                label,
                custodied_key,
                json,
            } => cli::binding::create(cli::binding::CreateArgs {
                name,
                prefix,
                upstream,
                labels: label,
                custodied_key,
                json,
            }),
            BindingCommands::Set {
                name,
                prefix,
                upstream,
                label,
                clear_labels,
                custodied_key,
                clear_custodied_key,
                identity_headers,
                json,
            } => cli::binding::set(cli::binding::SetArgs {
                name,
                prefix,
                upstream,
                labels: label,
                clear_labels,
                custodied_key,
                clear_custodied_key,
                identity_headers,
                json,
            }),
            BindingCommands::Delete { name } => cli::binding::delete(&name),
            BindingCommands::Route { command } => match command {
                BindingRouteCommands::Add {
                    name,
                    route,
                    upstream,
                    custodied_key,
                    json,
                } => cli::binding::route_add(cli::binding::RouteArgs {
                    name,
                    route,
                    upstream,
                    custodied_key,
                    json,
                }),
                BindingRouteCommands::Remove { name, route, json } => {
                    cli::binding::route_remove(&name, &route, json)
                }
            },
            BindingCommands::Credential { command } => match command {
                BindingCredentialCommands::Issue { name, class, json } => {
                    cli::binding::credential_issue(&name, &class, json)
                }
                BindingCredentialCommands::Revoke { name, class } => {
                    cli::binding::credential_revoke(&name, &class)
                }
                BindingCredentialCommands::List { name, json } => {
                    cli::binding::credential_list(&name, json)
                }
            },
        },
        Some(Commands::Policy { command }) => match command {
            PolicyCommands::List { json } => cli::policy::list(json),
            PolicyCommands::Show { name, json } => cli::policy::show(&name, json),
            PolicyCommands::Create {
                name,
                selector,
                limits,
                dry_run,
                yes,
                json,
            } => cli::policy::create(cli::policy::WriteArgs {
                name,
                selector: Some(selector),
                limits: limits.into(),
                clear: Vec::new(),
                rate_for: None,
                dry_run,
                yes,
                json,
            }),
            PolicyCommands::Change {
                name,
                selector,
                limits,
                clear,
                rate_for,
                dry_run,
                yes,
                json,
            } => cli::policy::change(cli::policy::WriteArgs {
                name,
                selector,
                limits: limits.into(),
                clear,
                rate_for,
                dry_run,
                yes,
                json,
            }),
            PolicyCommands::Delete {
                name,
                dry_run,
                yes,
                json,
            } => cli::policy::delete(&name, dry_run, yes, json),
            PolicyCommands::LoadCatalog {
                name,
                catalog,
                overwrite,
                dry_run,
                json,
            } => cli::policy::load_catalog(&name, &catalog, overwrite, dry_run, json),
        },
        Some(Commands::Hold {
            target,
            selector,

            dry_run,
            yes,
            json,
        }) => cli::hold::run(
            cli::hold::HoldVerb::Hold,
            cli::hold::HoldArgs {
                target,
                selector,

                dry_run,
                yes,
                json,
                ..Default::default()
            },
        ),
        Some(Commands::Release {
            target,
            selector,

            dry_run,
            yes,
            json,
        }) => cli::hold::run(
            cli::hold::HoldVerb::Release,
            cli::hold::HoldArgs {
                target,
                selector,

                dry_run,
                yes,
                json,
                ..Default::default()
            },
        ),
        Some(Commands::Reroute {
            target,
            selector,
            via,
            off,
            dry_run,
            yes,
            json,
        }) => cli::hold::run(
            cli::hold::HoldVerb::Reroute,
            cli::hold::HoldArgs {
                target,
                selector,
                via,
                off,
                dry_run,
                yes,
                json,
            },
        ),
        Some(Commands::Reject {
            target,
            selector,

            dry_run,
            yes,
            json,
        }) => cli::hold::run(
            cli::hold::HoldVerb::Reject,
            cli::hold::HoldArgs {
                target,
                selector,

                dry_run,
                yes,
                json,
                ..Default::default()
            },
        ),
        Some(Commands::Budget { command }) => match command {
            BudgetCommands::Show {
                target,
                selector,
                limit,
                cursor,
                json,
            } => cli::budget::show(cli::budget::ShowArgs {
                target,
                selector,
                limit,
                cursor,
                json,
            }),
            BudgetCommands::Set {
                target,
                selector,
                tokens_per_run,
                tokens_cumulative,
                dollars_per_run,
                dollars_cumulative,
                breach_action,
                clear,
                dry_run,
                yes,
                json,
            } => cli::budget::set(cli::budget::SetArgs {
                target,
                selector,
                tokens_per_run,
                tokens_cumulative,
                dollars_per_run,
                dollars_cumulative,
                breach_action,
                clear,
                dry_run,
                yes,
                json,
            }),
        },
        Some(Commands::Status { json }) => cli::status::run(json),
        Some(Commands::Events {
            selector,
            kinds,
            since,
            json,
            no_reconnect,
        }) => cli::events::run(cli::events::EventsArgs {
            selector,
            kinds,
            since,
            json,
            no_reconnect,
        }),
        #[cfg(feature = "top")]
        Some(Commands::Top {
            selector,
            limit,
            read_only,
            mouse,
            host,
            bearer_secret,
            ca_cert,
        }) => top::run(top::TopArgs {
            selector,
            limit,
            read_only,
            mouse,
            host,
            bearer_secret,
            ca_cert,
        }),
        Some(Commands::Why { target, json }) => cli::why::run(&target, json),
        Some(Commands::Doctor { json }) => cli::doctor::run(json),
        Some(Commands::Ps {
            selector,
            all,
            limit,
            cursor,
            json,
            wide,
        }) => cli::ps::run(cli::ps::PsArgs {
            selector,
            all,
            limit,
            cursor,
            json,
            wide,
        }),
        Some(Commands::Label { command }) => {
            let (verb, args, selector, dry_run, yes, json) = match command {
                LabelCommands::Set {
                    args,
                    selector,
                    dry_run,
                    yes,
                    json,
                } => (
                    cli::label::LabelVerb::Set,
                    args,
                    selector,
                    dry_run,
                    yes,
                    json,
                ),
                LabelCommands::Remove {
                    args,
                    selector,
                    dry_run,
                    yes,
                    json,
                } => (
                    cli::label::LabelVerb::Remove,
                    args,
                    selector,
                    dry_run,
                    yes,
                    json,
                ),
            };
            cli::label::run(cli::label::LabelArgs {
                verb,
                selector,
                args,
                dry_run,
                yes,
                json,
            })
        }
        None => {
            cli_command(colour).print_help()?;
            println!();
            Ok(())
        }
    }
}

/// The lifecycle verbs' shared arguments from their flags.
fn lifecycle_args(
    name: Option<String>,
    set: SetFlags,
    timeout_secs: Option<u64>,
    timeout_ms: Option<u64>,
) -> cli::lifecycle::LifecycleArgs {
    cli::lifecycle::LifecycleArgs {
        target: name,
        selector: set.selector,
        dry_run: set.dry_run,
        yes: set.yes,
        json: set.json,
        timeout_secs,
        timeout_ms,
    }
}

/// The CLI's clap command, its colour and styles following `colour`.
fn cli_command(colour: ColorChoice) -> clap::Command {
    let styles = ui::color::clap_styles(ui::palette::palette());
    let command = Cli::command()
        .color(colour.for_clap())
        .styles(styles.clone());
    // The top-level help lists the commands in groups (`ui::help`).
    let template = ui::help::grouped_template(&command, &styles);
    command.help_template(template)
}

/// The binary's command with colour off, for tests of its help.
#[cfg(test)]
pub(crate) fn cli_command_for_tests() -> clap::Command {
    cli_command(ColorChoice {
        stdout: false,
        stderr: false,
    })
}

/// Parse `args` (the program name first) as [`Cli::parse`] would, with clap's
/// own output coloured by `colour`. A usage error, `--help` or `--version`
/// comes back as the `clap::Error` that prints it.
fn parse_cli(args: &[std::ffi::OsString], colour: ColorChoice) -> Result<Cli, clap::Error> {
    let mut command = cli_command(colour);
    let help;
    let args = match send_help_args(args) {
        Some(asked) => {
            help = asked;
            &help[..]
        }
        None => args,
    };
    let mut matches = command.try_get_matches_from_mut(args)?;
    Cli::from_arg_matches_mut(&mut matches).map_err(|err| err.format(&mut command))
}

/// `hekma agent send --help` (or `-h`), with the flag straight after
/// `send`, as `hekma agent help send`: `send` takes no help flag, so text
/// that looks like one is sent (see [`AgentCommands::Send`]), but straight
/// after `send` the name is still to come and no text can be meant. Any
/// other argv is `None`.
fn send_help_args(args: &[std::ffi::OsString]) -> Option<Vec<std::ffi::OsString>> {
    let mut words = Vec::new();
    let mut send_at = 0;
    let mut index = 1;
    while index < args.len() {
        let arg = args[index].to_str()?;
        match arg {
            "--" => return None,
            // The global flag and its value, wherever it sits.
            "--color" => index += 1,
            _ if arg.starts_with("--color=") => {}
            "--help" | "-h" if words == ["agent", "send"] => {
                let mut asked: Vec<std::ffi::OsString> = args[..send_at].to_vec();
                asked.extend(args[send_at + 1..index].iter().cloned());
                asked.push("help".into());
                asked.push("send".into());
                return Some(asked);
            }
            _ if arg.starts_with('-') => return None,
            _ => {
                words.push(arg);
                if words.len() > 2 {
                    return None;
                }
                send_at = index;
            }
        }
        index += 1;
    }
    None
}

fn should_check_for_updates(command: &Option<Commands>) -> bool {
    matches!(command, Some(command) if !matches!(command, Commands::SelfUpdate { .. } | Commands::Serve { .. } | Commands::Shim { .. } | Commands::Status { .. }))
}

/// Classify a returned diagnostic into the documented, stable numeric exit
/// code (story 4-3, FR-26 / PRD §7), print its error block (`ui::diag`), and
/// terminate the process.
/// clap's own usage/parse errors already exit `2` and `--help`/`--version`
/// exit `0` from [`run`]'s parse (`clap::Error::exit`), so they never reach here; this maps
/// only the runtime diagnostics, with any unmapped error falling to `1`
/// (preserving the pre-4-3 behavior). See `exit_code::classify`.
#[cfg(not(tarpaulin_include))]
pub fn handle_error_and_exit(err: Box<dyn std::error::Error>) -> ! {
    let code = exit_code::classify(err.as_ref());
    // A refusal the command already printed (a dry run's plan line) keeps
    // its exit code and is not said twice.
    if !err.is::<error::AlreadyReported>() {
        let near = ui::diag::subject(err.as_ref()).and_then(cli::agent::nearest_registered);
        ui::error_block(err.as_ref(), code.code(), near);
    }
    std::process::exit(code.code());
}

/// Stack reserved for the thread the CLI runs on ([`run_on_cli_stack`]).
///
/// The OS main thread cannot be trusted with the CLI: it is 8 MiB on
/// Linux/macOS but only 1 MiB on Windows, and clap's derive expands every
/// subcommand tree into ONE builder function per enum whose UNOPTIMIZED
/// (dev-profile) frame holds all the `Command` temporaries at once — the
/// `Commands` enum alone is ~600 KiB, its `agent` child ~330 KiB, nested
/// calls on top of each other. That sum crossed 1 MiB on Windows when two
/// stories each added subcommands (24-1's shim + 19-5's flags passed CI
/// separately; the merge overflowed the stack inside `Cli::parse()` before
/// a single line of `main` logic ran, e.g. `hekma agent register`). Every
/// further subcommand grows it again, so the CLI gets a stack sized for the
/// growth, not for today. Reserved, not committed: pages are touched only
/// as used (Unix `mmap`, Windows reserve-then-commit).
pub const CLI_STACK_BYTES: usize = 16 * 1024 * 1024;

/// Run `work` on a thread with [`CLI_STACK_BYTES`] of stack and wait for it.
///
/// Surfaced, not silent (AI-18): when the big-stack thread cannot be created
/// the fact is noted on stderr and `work` runs on the calling thread
/// instead (a smaller stack, but the command still runs). A panic in `work`
/// is re-raised on the caller, so the process keeps Rust's own panic exit.
/// The worker is named `main`, so a panic message names the same thread it
/// always did.
pub fn run_on_cli_stack<F>(work: F)
where
    F: FnOnce() + Send + 'static,
{
    // The closure moves into the thread; hand it back through a shared slot
    // so a failed spawn can still run it inline.
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(work)));
    let worker_slot = std::sync::Arc::clone(&slot);
    let spawned = std::thread::Builder::new()
        .name("main".to_string())
        .stack_size(CLI_STACK_BYTES)
        .spawn(move || {
            let work = worker_slot.lock().ok().and_then(|mut taken| taken.take());
            if let Some(work) = work {
                work();
            }
        });
    match spawned {
        Ok(handle) => {
            if let Err(panic) = handle.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(err) => {
            ui::warning(format!(
                "could not start the {} MiB command thread ({err}); running on the default \
                 stack, which may be too small for this command",
                CLI_STACK_BYTES / (1024 * 1024)
            ));
            let work = slot.lock().ok().and_then(|mut taken| taken.take());
            if let Some(work) = work {
                work();
            }
        }
    }
}

/// The body of both shipped binaries' `main`: [`run`] on the CLI stack
/// ([`run_on_cli_stack`]), a failure mapped to its exit code
/// ([`handle_error_and_exit`]).
#[cfg(not(tarpaulin_include))]
pub fn main_entry() {
    run_on_cli_stack(|| {
        if let Err(err) = run() {
            handle_error_and_exit(err);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cli_stack_runs_work_deeper_than_a_windows_main_thread_allows() {
        // A Windows main thread has 1 MiB; the CLI thread must hold a frame
        // several times that (the dev-profile clap builders are ~1 MiB deep
        // today and grow with every subcommand).
        let (tx, rx) = std::sync::mpsc::channel();
        run_on_cli_stack(move || {
            let big = [7u8; 4 * 1024 * 1024];
            tx.send(
                std::hint::black_box(&big)
                    .iter()
                    .map(|b| u64::from(*b))
                    .sum::<u64>(),
            )
            .unwrap();
        });
        assert_eq!(rx.recv().unwrap(), 7 * 4 * 1024 * 1024);
    }

    #[test]
    fn the_cli_stack_thread_is_named_main_and_reraises_a_panic() {
        let (tx, rx) = std::sync::mpsc::channel();
        run_on_cli_stack(move || {
            tx.send(std::thread::current().name().map(str::to_owned))
                .unwrap();
        });
        assert_eq!(rx.recv().unwrap().as_deref(), Some("main"));

        let outcome = std::panic::catch_unwind(|| {
            run_on_cli_stack(|| panic!("boom from the command thread"));
        });
        let payload = outcome.expect_err("the worker's panic must reach the caller");
        assert_eq!(
            payload.downcast_ref::<&str>().copied(),
            Some("boom from the command thread")
        );
    }

    #[test]
    fn parsing_the_whole_command_tree_works_on_the_cli_stack() {
        // The overflow happened inside clap's builder expansion: build the
        // full tree and parse a deep command on the same kind of thread the
        // binaries use.
        run_on_cli_stack(|| {
            Cli::command().debug_assert();
            let cli = Cli::try_parse_from(["hekma", "agent", "register", "demo", "--kind", "mock"])
                .expect("a registered command parses");
            assert!(cli.command.is_some());
        });
    }

    #[test]
    fn test_cli_struct_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn test_cli_subcommands_exist() {
        let cmd = Cli::command();
        // The two agent-runner-relevant top-level commands are PRESENT.
        assert!(cmd.find_subcommand("self-update").is_some());
        assert!(cmd.find_subcommand("agent").is_some());
        // Single canonical Fleet surface (Epic 9): every retired skill-manager
        // command is ABSENT at the TOP LEVEL, so `hekma agent list`/`show` is the one
        // canonical way to list/show the Fleet. These are top-level lookups on
        // `Cli::command()`, which only sees `agent` + `self-update`; `list`/`show`/
        // `remove` remain valid `hekma agent` SUBcommands, so this MUST stay a
        // top-level check — never a recursive/agent-tree search (that would
        // false-fail against the live `hekma agent list`/`show`/`remove`).
        for retired in [
            "init",
            "install",
            "search",
            "upgrade",
            "publish",
            "list",
            "show",
            "uninstall",
            "remove",
        ] {
            assert!(
                cmd.find_subcommand(retired).is_none(),
                "retired command `{retired}` must not exist at the top level",
            );
        }
        // `doctor` was the skill manager's, retired in 0.6.0; 0.13.0 brings
        // the name back for the agent runner's own checks (the terminal
        // plan's 6.5, schema approved under D12), not the old command.
        assert!(cmd.find_subcommand("doctor").is_some());
    }

    #[test]
    fn test_cli_identity_is_agent_framed_not_skills() {
        // Epic 9 rebrand: the top-level clap identity and the crate description
        // present Hekma as the agent runner, with no skills-package-manager
        // framing (mirrors `test_cli_help_includes_license_and_repository`).
        let about = Cli::command()
            .get_about()
            .expect("about should be set")
            .to_string()
            .to_lowercase();
        assert!(
            !about.contains("agentic")
                && !about.contains("skills package manager")
                && !about.contains("package manager"),
            "about still carries skills/package-manager framing: {about}",
        );
        assert!(
            about.contains("agent"),
            "about is not agent-framed: {about}"
        );

        let description = env!("CARGO_PKG_DESCRIPTION").to_lowercase();
        assert!(
            !description.contains("skills package manager")
                && !description.contains("package manager"),
            "description still carries package-manager framing: {description}",
        );
        assert!(
            description.contains("agent"),
            "description is not agent-framed: {description}",
        );
    }

    #[test]
    fn test_agent_subcommands_exist() {
        let cmd = Cli::command();
        let agent = cmd
            .find_subcommand("agent")
            .expect("agent subcommand should exist");
        assert!(agent.get_subcommands().any(|c| c.get_name() == "register"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "remove"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "start"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "stop"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "pause"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "resume"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "send"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "logs"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "usage"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "list"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "show"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "config"));
        assert!(agent.get_subcommands().any(|c| c.get_name() == "memory"));
        assert!(agent
            .get_subcommands()
            .any(|c| c.get_name() == "governance-vectors"));
    }

    #[test]
    fn test_agent_config_parse() {
        // Story 2-1: `config set <name> <key> <value>` and
        // `config get <name> [key]` parse (a nested subcommand).
        assert!(
            Cli::try_parse_from(["hekma", "agent", "config", "set", "demo", "model", "gpt-4"])
                .is_ok()
        );
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "get", "demo"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "get", "demo", "model"]).is_ok());
        // Story 2-3: `config get` accepts `--json` (whole config or single key).
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "get", "demo", "--json"]).is_ok());
        assert!(Cli::try_parse_from([
            "hekma", "agent", "config", "get", "demo", "model", "--json"
        ])
        .is_ok());
        // set requires all three positional args.
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "set", "demo", "model"]).is_err());
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "set", "demo"]).is_err());
        // get requires at least a name.
        assert!(Cli::try_parse_from(["hekma", "agent", "config", "get"]).is_err());
        // config requires a subcommand.
        assert!(Cli::try_parse_from(["hekma", "agent", "config"]).is_err());
    }

    #[test]
    fn test_agent_memory_parse() {
        // Story 5-1: `memory attach <name> --kind <kind>` and `memory detach
        // <name>` parse (a nested subcommand, mirroring `config`).
        assert!(Cli::try_parse_from([
            "hekma",
            "agent",
            "memory",
            "attach",
            "demo",
            "--kind",
            "filesystem"
        ])
        .is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "memory", "detach", "demo"]).is_ok());
        // attach requires --kind.
        assert!(Cli::try_parse_from(["hekma", "agent", "memory", "attach", "demo"]).is_err());
        // attach requires a name.
        assert!(Cli::try_parse_from([
            "hekma",
            "agent",
            "memory",
            "attach",
            "--kind",
            "filesystem"
        ])
        .is_err());
        // detach requires a name.
        assert!(Cli::try_parse_from(["hekma", "agent", "memory", "detach"]).is_err());
        // memory requires a subcommand.
        assert!(Cli::try_parse_from(["hekma", "agent", "memory"]).is_err());
        // The kind value is NOT validated by clap (an unknown token is a runtime
        // usage diagnostic, exit 2 — pinned in the agent_cli integration tests).
        assert!(Cli::try_parse_from([
            "hekma", "agent", "memory", "attach", "demo", "--kind", "bogus"
        ])
        .is_ok());
    }

    #[test]
    fn test_agent_governance_vectors_parse() {
        // Story 19-1: `governance-vectors` and `governance-vectors --json`
        // parse; the verb takes no positional arguments.
        assert!(Cli::try_parse_from(["hekma", "agent", "governance-vectors"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "governance-vectors", "--json"]).is_ok());
        // No positional arguments exist.
        assert!(
            Cli::try_parse_from(["hekma", "agent", "governance-vectors", "extra"]).is_err(),
            "governance-vectors takes no positional argument"
        );
    }

    #[test]
    fn test_agent_start_stop_parse() {
        // `start <name>` and `stop <name> [--timeout <secs>]` parse.
        assert!(Cli::try_parse_from(["hekma", "agent", "start", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "stop", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "stop", "svc", "--timeout", "10"]).is_ok());
        // start requires a name.
        assert!(Cli::try_parse_from(["hekma", "agent", "start"]).is_err());
        // --timeout must be a number.
        assert!(
            Cli::try_parse_from(["hekma", "agent", "stop", "svc", "--timeout", "abc"]).is_err()
        );
    }

    #[test]
    fn test_agent_list_and_show_accept_json_flag() {
        // Story 1-7: `--json` is ADDED to the Agent `list`/`show` subcommands
        // (they took none before). Bare forms and the `--json` forms both parse.
        assert!(Cli::try_parse_from(["hekma", "agent", "list"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "list", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "show", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "show", "svc", "--json"]).is_ok());
        // `show --json` still requires a name.
        assert!(Cli::try_parse_from(["hekma", "agent", "show", "--json"]).is_err());
    }

    #[test]
    fn test_agent_pause_resume_parse() {
        // `pause <name>` and `resume <name>` parse (story 1-5).
        assert!(Cli::try_parse_from(["hekma", "agent", "pause", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "resume", "svc"]).is_ok());
        // Both require a name.
        assert!(Cli::try_parse_from(["hekma", "agent", "pause"]).is_err());
        assert!(Cli::try_parse_from(["hekma", "agent", "resume"]).is_err());
    }

    #[test]
    fn test_agent_send_parse() {
        // `send <name> <text>` parses (story 4-1); a multi-word text is a
        // single quoted positional, mirroring `config set`'s per-value
        // positional convention.
        assert!(Cli::try_parse_from(["hekma", "agent", "send", "svc", "hi"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "send", "svc", "hello there"]).is_ok());
        // Missing text, or missing both, is a clap error.
        assert!(Cli::try_parse_from(["hekma", "agent", "send", "svc"]).is_err());
        assert!(Cli::try_parse_from(["hekma", "agent", "send"]).is_err());
    }

    #[test]
    fn test_agent_send_text_is_hyphen_safe_and_help_is_not_intercepted() {
        // M1 fix (review of #79): a `text` value starting with a hyphen must
        // parse as a LITERAL value, not be rejected as an unrecognized flag
        // and not be silently swallowed as this CLI's own `--help`/`-h`.
        let parsed = Cli::try_parse_from(["hekma", "agent", "send", "x", "-5 degrees"])
            .expect("a hyphen-leading text value must parse, not error");
        let Some(Commands::Agent {
            command: AgentCommands::Send { name, text, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Send)");
        };
        assert_eq!(name, "x");
        assert_eq!(text, "-5 degrees");

        // The specific silent-success bug: `text == "--help"` used to be
        // intercepted as a request for CLI help (Err(DisplayHelp), which
        // `Parser::parse()` renders by printing help and exiting 0 — NOTHING
        // sent, yet a caller checking only the exit code believed it
        // succeeded). It must now parse OK with the literal value retained.
        let parsed = Cli::try_parse_from(["hekma", "agent", "send", "x", "--help"])
            .expect("--help as a text value must not be intercepted as CLI help");
        let Some(Commands::Agent {
            command: AgentCommands::Send { name, text, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Send)");
        };
        assert_eq!(name, "x");
        assert_eq!(text, "--help");

        // `-h` (the short form) must be treated identically.
        let parsed = Cli::try_parse_from(["hekma", "agent", "send", "x", "-h"])
            .expect("-h as a text value must not be intercepted as CLI help");
        let Some(Commands::Agent {
            command: AgentCommands::Send { text, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Send)");
        };
        assert_eq!(text, "-h");
    }

    /// `agent send` as [`parse_cli`] parses it: the send's name, text and
    /// `--json`, or the clap error.
    fn parse_send(args: &[&str]) -> Result<(String, String, bool), clap::Error> {
        let argv: Vec<std::ffi::OsString> = std::iter::once("hekma")
            .chain(args.iter().copied())
            .map(Into::into)
            .collect();
        let cli = parse_cli(
            &argv,
            ColorChoice {
                stdout: false,
                stderr: false,
            },
        )?;
        let Some(Commands::Agent {
            command: AgentCommands::Send { name, json, text },
        }) = cli.command
        else {
            panic!("expected Agent(Send) for {args:?}");
        };
        Ok((name, text, json))
    }

    // Cites int-zmhadn#ac2

    #[test]
    fn test_agent_send_help_straight_after_send_prints_the_help() {
        for flag in ["--help", "-h"] {
            let err = parse_send(&["agent", "send", flag]).expect_err("help, not a send");
            assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp, "{flag}");
            let text = err.to_string();
            assert!(text.contains("Usage: hekma agent send"), "{text}");
            assert!(text.contains("--json"), "{text}");
            assert_eq!(err.exit_code(), 0);
        }
        // The global colour flag may sit anywhere before it.
        for args in [
            &["--color", "never", "agent", "send", "--help"][..],
            &["agent", "--color=never", "send", "-h"][..],
        ] {
            let err = parse_send(args).expect_err("help, not a send");
            assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp, "{args:?}");
        }
    }

    #[test]
    fn test_send_help_args_rewrites_only_a_help_flag_straight_after_send() {
        let os =
            |args: &[&str]| -> Vec<std::ffi::OsString> { args.iter().map(Into::into).collect() };
        assert_eq!(
            send_help_args(&os(&["hekma", "agent", "send", "--help"])),
            Some(os(&["hekma", "agent", "help", "send"]))
        );
        assert_eq!(
            send_help_args(&os(&["hekma", "--color", "always", "agent", "send", "-h"])),
            Some(os(&["hekma", "--color", "always", "agent", "help", "send"]))
        );
        // After the name, after `--`, under another verb or with a flag in
        // between, nothing is rewritten.
        for args in [
            &["hekma", "agent", "send", "a", "--help"][..],
            &["hekma", "agent", "send", "--", "--help"][..],
            &["hekma", "agent", "logs", "--help"][..],
            &["hekma", "agent", "send", "--json", "--help"][..],
            &["hekma", "run", "agent", "send", "--help"][..],
            &["hekma"][..],
        ] {
            assert_eq!(send_help_args(&os(args)), None, "{args:?}");
        }
    }

    // Cites int-zmhadn#ac2

    #[test]
    fn test_agent_send_keeps_flag_like_text_and_takes_flags_before_the_text() {
        // An unknown flag after the name is text, and so is anything after `--`.
        assert_eq!(
            parse_send(&["agent", "send", "a", "--foo"]).unwrap(),
            ("a".into(), "--foo".into(), false)
        );
        assert_eq!(
            parse_send(&["agent", "send", "a", "--", "-x"]).unwrap(),
            ("a".into(), "-x".into(), false)
        );
        assert_eq!(
            parse_send(&["agent", "send", "a", "--", "--json"]).unwrap(),
            ("a".into(), "--json".into(), false)
        );
        // `--help` after the name is still text (sending it, never help).
        assert_eq!(
            parse_send(&["agent", "send", "a", "--help"]).unwrap(),
            ("a".into(), "--help".into(), false)
        );
        // Flags go before the text: `--json` before or after the name.
        assert_eq!(
            parse_send(&["agent", "send", "a", "--json", "hello"]).unwrap(),
            ("a".into(), "hello".into(), true)
        );
        assert_eq!(
            parse_send(&["agent", "send", "--json", "a", "hello"]).unwrap(),
            ("a".into(), "hello".into(), true)
        );
        // Unquoted words after the text are a usage error, not more text.
        let err = parse_send(&["agent", "send", "a", "hello", "world"]).unwrap_err();
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn test_agent_verb_json_and_logs_flags_parse() {
        for args in [
            &["hekma", "agent", "start", "a", "--json"][..],
            &["hekma", "agent", "start", "a", "--follow"][..],
            &["hekma", "agent", "start", "a", "-f", "--detach"][..],
            &[
                "hekma", "agent", "register", "a", "--kind", "mock", "--json",
            ][..],
            &["hekma", "agent", "remove", "a", "--json"][..],
            &["hekma", "agent", "logs", "a", "--tail", "5"][..],
            &[
                "hekma", "agent", "logs", "a", "--stream", "engine", "--follow",
            ][..],
            &[
                "hekma", "agent", "logs", "a", "--stream", "out", "--tail", "0",
            ][..],
        ] {
            assert!(Cli::try_parse_from(args).is_ok(), "{args:?}");
        }
        for args in [
            &["hekma", "agent", "start", "a", "--follow", "--json"][..],
            &["hekma", "agent", "logs", "a", "--stream", "stdout"][..],
            &["hekma", "agent", "logs", "a", "--tail", "-1"][..],
        ] {
            assert!(Cli::try_parse_from(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn test_agent_logs_parse() {
        // `logs <name>` and `logs <name> --follow`/`-f` parse (story 4-2), plus
        // `logs <name> --json` and the `--follow --json` combination (story 4-3).
        assert!(Cli::try_parse_from(["hekma", "agent", "logs", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "logs", "svc", "--follow"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "logs", "svc", "-f"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "logs", "svc", "--json"]).is_ok());
        assert!(
            Cli::try_parse_from(["hekma", "agent", "logs", "svc", "--follow", "--json"]).is_ok()
        );
        // Missing name is a clap error.
        assert!(Cli::try_parse_from(["hekma", "agent", "logs"]).is_err());

        // The bare form defaults follow AND json to false; --follow/-f sets follow,
        // --json sets json.
        let parsed = Cli::try_parse_from(["hekma", "agent", "logs", "svc"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Logs {
                name, follow, json, ..
            },
        }) = parsed.command
        else {
            panic!("expected Agent(Logs)");
        };
        assert_eq!(name, "svc");
        assert!(!follow);
        assert!(!json);

        let parsed = Cli::try_parse_from(["hekma", "agent", "logs", "svc", "-f"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Logs { follow, json, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Logs)");
        };
        assert!(follow);
        assert!(!json);

        let parsed = Cli::try_parse_from(["hekma", "agent", "logs", "svc", "--json"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Logs { json, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Logs)");
        };
        assert!(json);
    }

    #[test]
    fn test_agent_usage_parse() {
        // Story 4-3: `usage` (Fleet-wide), `usage <name>`, and either with `--json`
        // all parse — the optional positional name mirrors `show`/`list`'s duality.
        assert!(Cli::try_parse_from(["hekma", "agent", "usage"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "usage", "svc"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "usage", "--json"]).is_ok());
        assert!(Cli::try_parse_from(["hekma", "agent", "usage", "svc", "--json"]).is_ok());

        // No name → None (the Fleet-wide form); a name → Some.
        let parsed = Cli::try_parse_from(["hekma", "agent", "usage", "--json"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Usage { name, json, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Usage)");
        };
        assert_eq!(name, None);
        assert!(json);

        let parsed = Cli::try_parse_from(["hekma", "agent", "usage", "svc"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Usage { name, json, since },
        }) = parsed.command
        else {
            panic!("expected Agent(Usage)");
        };
        assert_eq!(name.as_deref(), Some("svc"));
        assert!(!json);
        assert_eq!(since, None);

        let parsed =
            Cli::try_parse_from(["hekma", "agent", "usage", "svc", "--since", "24h"]).unwrap();
        let Some(Commands::Agent {
            command: AgentCommands::Usage { since, .. },
        }) = parsed.command
        else {
            panic!("expected Agent(Usage)");
        };
        assert_eq!(since.as_deref(), Some("24h"));
    }

    #[test]
    fn the_read_commands_parse_and_status_runs_no_passive_update_check() {
        let parsed = Cli::try_parse_from(["hekma", "status", "--json"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Status { json: true })
        ));
        assert!(!should_check_for_updates(&parsed.command));
        let parsed = Cli::try_parse_from([
            "hekma",
            "events",
            "--selector",
            "env=prod",
            "--kinds",
            "run",
            "--since",
            "7",
            "--json",
        ])
        .unwrap();
        let Some(Commands::Events {
            selector,
            kinds,
            since,
            json,
            no_reconnect,
        }) = parsed.command
        else {
            panic!("expected Events");
        };
        assert_eq!(selector.as_deref(), Some("env=prod"));
        assert_eq!(kinds.as_deref(), Some("run"));
        assert_eq!(since, Some(7));
        assert!(json);
        assert!(!no_reconnect);
        assert!(Cli::try_parse_from(["hekma", "events", "--since", "-1"]).is_err());
        let parsed = Cli::try_parse_from(["hekma", "why", "pay-triage"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Why { ref target, json: false }) if target == "pay-triage"
        ));
        assert!(Cli::try_parse_from(["hekma", "why"]).is_err());
        let parsed = Cli::try_parse_from(["hekma", "doctor"]).unwrap();
        assert!(matches!(
            parsed.command,
            Some(Commands::Doctor { json: false })
        ));
        assert!(should_check_for_updates(&parsed.command));
        let parsed = Cli::try_parse_from([
            "hekma", "calls", "summary", "--by", "day", "--run", "s3hsj3", "--json",
        ])
        .unwrap();
        let Some(Commands::Calls {
            command: CallsCommands::Summary { by, run, json, .. },
        }) = parsed.command
        else {
            panic!("expected Calls(Summary)");
        };
        assert_eq!(by.as_deref(), Some("day"));
        assert_eq!(run.as_deref(), Some("s3hsj3"));
        assert!(json);
    }

    #[test]
    fn test_agent_register_requires_kind_or_manifest() {
        // Neither flag → clap error (required_unless_present).
        assert!(Cli::try_parse_from(["hekma", "agent", "register", "demo"]).is_err());
        // --kind alone parses.
        assert!(
            Cli::try_parse_from(["hekma", "agent", "register", "demo", "--kind", "mock"]).is_ok()
        );
        // --manifest alone parses.
        assert!(
            Cli::try_parse_from(["hekma", "agent", "register", "demo", "--manifest", "./a"])
                .is_ok()
        );
        // Both together → conflict error.
        assert!(Cli::try_parse_from([
            "hekma",
            "agent",
            "register",
            "demo",
            "--kind",
            "mock",
            "--manifest",
            "./a"
        ])
        .is_err());
    }

    #[test]
    fn test_cli_help_includes_license_and_repository() {
        let help = Cli::command().render_help().to_string();
        assert!(help.contains("License: Apache License Version 2.0"));
        assert!(help.contains("Repository: https://github.com/Ktesio/hekma"));
    }

    #[test]
    fn test_help_footer_license_title_matches_shipped_license() {
        // Drift guard: HELP_FOOTER prints the license title as a literal
        // (Cargo exposes no CARGO_PKG_LICENSE under `license-file`). If the
        // shipped LICENSE is ever retitled, this fails CI instead of
        // `hekma --help` silently advertising a license the repo no longer
        // ships. The title must appear in the binding text below the
        // separator, not just the non-binding preface.
        let license = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE"));
        // The license title the footer claims (first line, after the
        // prefix) — asserted against the SHIPPED LICENSE below, so a
        // LICENSE retitle fails CI instead of the footer advertising
        // terms the file no longer carries. (The footer's parenthetical
        // SPDX suffix is cosmetic and not part of the match.)
        let footer_title = HELP_FOOTER
            .strip_prefix("License: ")
            .and_then(|rest| rest.split('\n').next())
            .and_then(|rest| rest.split(" (").next())
            .expect("HELP_FOOTER must start with the license title");
        let title = footer_title;
        // Whitespace-normalized matching: the canonical Apache-2.0 text
        // wraps its title across lines ("Apache License\n Version 2.0"),
        // so the title only matches after normalization. (The footer's
        // parenthetical SPDX suffix is cosmetic and not part of the match.)
        let normalize = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let binding = license;
        assert!(
            normalize(binding).contains(&normalize(title)),
            "LICENSE's terms must contain the printed license title {title:?}"
        );
    }

    #[test]
    fn the_color_flag_is_global_and_parsed_where_clap_reads_flags() {
        let off = ColorChoice {
            stdout: false,
            stderr: false,
        };
        let parse = |line: &str| {
            let args: Vec<std::ffi::OsString> = line.split(' ').map(Into::into).collect();
            parse_cli(&args, off)
        };
        assert_eq!(parse("hekma agent list").unwrap().color, ColorWhen::Auto);
        assert_eq!(
            parse("hekma --color never agent list").unwrap().color,
            ColorWhen::Never
        );
        assert_eq!(
            parse("hekma ps --all --color=always").unwrap().color,
            ColorWhen::Always
        );
        // `agent send`'s text takes a leading hyphen, but `--color` is still
        // the global flag there (as a value-less one, a usage error); after
        // `--` it is the text.
        let as_flag = parse("hekma agent send x --color never hi").unwrap();
        assert_eq!(as_flag.color, ColorWhen::Never);
        assert_eq!(
            parse("hekma agent send x --color")
                .err()
                .map(|err| err.exit_code()),
            Some(2)
        );
        let as_text = parse("hekma agent send x -- --color").unwrap();
        assert_eq!(as_text.color, ColorWhen::Auto);
        let Some(Commands::Agent {
            command: AgentCommands::Send { text, .. },
        }) = as_text.command
        else {
            panic!("expected agent send");
        };
        assert_eq!(text, "--color");
        assert_eq!(
            parse("hekma agent send x hi --color never").unwrap().color,
            ColorWhen::Never
        );
        assert_eq!(
            parse("hekma --color never agent send x hi").unwrap().color,
            ColorWhen::Never
        );
        // `agent config set`'s value takes a leading hyphen the same way, and
        // `--color` is the flag there too, the value only after `--`.
        assert_eq!(
            parse("hekma agent config set x agent.k --color=red")
                .err()
                .map(|err| err.exit_code()),
            Some(2)
        );
        let as_value = parse("hekma agent config set x agent.k -- --color=red").unwrap();
        let Some(Commands::Agent {
            command:
                AgentCommands::Config {
                    command: ConfigCommands::Set { value, .. },
                },
        }) = as_value.command
        else {
            panic!("expected agent config set");
        };
        assert_eq!(value, "--color=red");
        let dash_value = parse("hekma agent config set x agent.k -x").unwrap();
        assert_eq!(dash_value.color, ColorWhen::Auto);
        // A bad value, an unknown subcommand and --help come back as clap's
        // errors, with clap's exit codes.
        let bad = parse("hekma --color sometimes ps")
            .err()
            .expect("a usage error");
        assert_eq!(bad.exit_code(), 2);
        assert!(bad.use_stderr());
        let bogus = parse("hekma --color never bogus")
            .err()
            .expect("a usage error");
        assert_eq!(bogus.kind(), clap::error::ErrorKind::InvalidSubcommand);
        let help = parse("hekma --help").err().expect("help is clap's exit");
        assert_eq!(help.exit_code(), 0);
        assert!(!help.use_stderr());
        // Uncoloured, the help clap renders is the grouped help with no
        // escape codes: the colour settings change no words.
        assert_eq!(
            help.to_string(),
            cli_command_for_tests().render_help().to_string(),
            "the colour settings change no words"
        );
        assert!(!help.to_string().contains('\u{1b}'));
    }

    #[test]
    fn test_cli_without_subcommand_is_allowed_for_help_display() {
        let cli = Cli::try_parse_from(["hekma"]).expect("bare hekma should parse");
        assert!(cli.command.is_none());
    }

    #[test]
    fn test_subcommand_help_includes_details_and_examples() {
        for (command, detail) in [
            ("self-update", "Updates the hekma binary"),
            ("agent", "Manages Agent Instances"),
        ] {
            let mut cmd = Cli::command();
            let help = cmd
                .find_subcommand_mut(command)
                .expect("subcommand should exist")
                .render_help()
                .to_string();
            assert!(help.contains(detail), "{} help missing detail", command);
            assert!(help.contains("Example"), "{} help missing example", command);
        }
    }

    /// Render the short and long help of `cmd` and every nested subcommand.
    fn collect_help(cmd: &mut clap::Command, path: &str, out: &mut Vec<(String, String)>) {
        out.push((path.to_string(), cmd.render_help().to_string()));
        out.push((path.to_string(), cmd.render_long_help().to_string()));
        for sub in cmd.get_subcommands_mut() {
            let sub_path = format!("{path} {}", sub.get_name());
            collect_help(sub, &sub_path, out);
        }
    }

    #[test]
    fn test_help_text_carries_no_retired_names_or_planning_ids() {
        // Help text is read by users: no retired `kt` command, no internal
        // planning ids or review notes, and no old product name for Hekma.
        let mut root = Cli::command();
        root.build();
        let mut pages = Vec::new();
        collect_help(&mut root, "hekma", &mut pages);
        assert!(
            pages.iter().any(|(path, _)| path == "hekma agent send"),
            "the walk must reach nested subcommands"
        );
        let banned = [
            "kt agent",
            "`kt",
            "FR-",
            "NFR-",
            "AD-1",
            "AD-2",
            "AD-9",
            "AI-",
            "DC-",
            "story ",
            "Story ",
            "Epic",
            "ratified",
            "review finding",
            "review of #",
            "M1 fix",
            "honest seed",
            "its park",
            "docs/control-api.md",
        ];
        for (path, help) in &pages {
            for term in banned {
                assert!(
                    !help.contains(term),
                    "`{path}` help contains {term:?}:\n{help}"
                );
            }
            // The repository URL keeps the GitHub org name; any other
            // "Ktesio" would be the old product name.
            assert!(
                !help.replace("github.com/Ktesio/", "").contains("Ktesio"),
                "`{path}` help names Ktesio:\n{help}"
            );
        }
    }

    #[test]
    fn test_self_update_skips_passive_update_check() {
        let cli = Cli::try_parse_from(["hekma", "self-update"]).expect("self-update should parse");

        assert!(!should_check_for_updates(&cli.command));
    }

    #[test]
    fn test_serve_skips_passive_update_check() {
        // Review finding 11: `serve` is the OTHER passive surface — a
        // long-running host is not a point-in-time command, and its stderr
        // stream carries host diagnostics, not update notices. Pinned as the
        // sibling of the self-update pin.
        let cli = Cli::try_parse_from(["hekma", "serve"]).expect("serve should parse");

        assert!(!should_check_for_updates(&cli.command));
    }

    #[test]
    fn test_serve_control_api_flag_pair_lands_in_the_right_fields() {
        // Review item 24(a): the Control-API flags are pinned at BOTH
        // binary surfaces. This pin holds the clap parse — the pair's values
        // land in the RIGHT fields, and each half ALONE is refused. The
        // real-binary wiring leg (the secret resolved from the secrets file,
        // the bearer answered over the wire) lives in
        // `crates/hekma/tests/serve_cli.rs`.
        let cli = Cli::try_parse_from([
            "hekma",
            "serve",
            "--listen",
            "127.0.0.1:8477",
            "--bearer-secret",
            "CONTROL_BEARER",
        ])
        .expect("the flag pair parses");
        let Some(Commands::Serve {
            listen,
            bearer_secret,
            ..
        }) = &cli.command
        else {
            panic!("expected the serve subcommand");
        };
        assert_eq!(
            *listen,
            Some("127.0.0.1:8477".parse().unwrap()),
            "the listen address lands in the listen field"
        );
        assert_eq!(
            bearer_secret.as_deref(),
            Some("CONTROL_BEARER"),
            "the bearer NAME lands in the bearer_secret field"
        );

        // Each half ALONE is refused (clap's `requires` — the API never
        // serves unauthenticated, and a bearer without a listener is inert).
        match Cli::try_parse_from(["hekma", "serve", "--listen", "127.0.0.1:8477"]) {
            Ok(_) => panic!("--listen without --bearer-secret must be refused"),
            Err(err) => assert!(
                err.use_stderr(),
                "a half-pair is a usage error, not a silent default"
            ),
        }
        if Cli::try_parse_from(["hekma", "serve", "--bearer-secret", "CONTROL_BEARER"]).is_ok() {
            panic!("--bearer-secret without --listen must be refused");
        }
    }

    #[test]
    fn test_serve_log_capture_flag_parses_and_lands_in_the_right_field() {
        // Story 17-4 (the 17-3 parse-pin lesson): `--log-capture` is pinned
        // at BOTH binary surfaces. This pin holds the clap parse — every
        // accepted value lands in the RIGHT field, the default is `full`,
        // and an invalid value is a PARSE refusal (never a silent default to
        // a different mode).
        let default = Cli::try_parse_from(["hekma", "serve"]).expect("bare serve parses");
        let Some(Commands::Serve { log_capture, .. }) = &default.command else {
            panic!("expected the serve subcommand");
        };
        assert_eq!(
            *log_capture, None,
            "no flag parses as None — the default lives ONLY in serve::run \
             (review finding 19: no clap default_value duplicates it)"
        );

        for (text, expected) in [
            ("full", hekma_engine::LogCaptureMode::Full),
            ("metadata", hekma_engine::LogCaptureMode::Metadata),
            ("off", hekma_engine::LogCaptureMode::Off),
        ] {
            let cli = Cli::try_parse_from(["hekma", "serve", "--log-capture", text])
                .unwrap_or_else(|err| panic!("--log-capture {text} must parse: {err}"));
            let Some(Commands::Serve { log_capture, .. }) = &cli.command else {
                panic!("expected the serve subcommand");
            };
            assert_eq!(
                *log_capture,
                Some(expected),
                "--log-capture {text} lands in the log_capture field"
            );
        }

        match Cli::try_parse_from(["hekma", "serve", "--log-capture", "sometimes"]) {
            Ok(_) => panic!("an invalid mode must be a parse refusal"),
            Err(err) => assert!(
                err.use_stderr(),
                "an invalid mode is a usage error naming the accepted values"
            ),
        }
    }

    #[test]
    fn test_serve_otlp_flags_parse_and_headers_require_the_endpoint() {
        // The OTLP flags are pinned at the clap surface too: the endpoint
        // lands in its field, the headers ride as the RAW spec string (the
        // parse into typed values happens once, in serve::run), the
        // interval has clap-range bounds, and `--otlp-headers` without
        // `--otlp-endpoint` is refused (the exporter never half-exists).
        let cli = Cli::try_parse_from([
            "hekma",
            "serve",
            "--otlp-endpoint",
            "http://127.0.0.1:4318",
            "--otlp-headers",
            "authorization=secret:OTLP_AUTH",
            "--otlp-flush-interval",
            "30",
        ])
        .expect("the otlp flag set parses");
        let Some(Commands::Serve {
            otlp_endpoint,
            otlp_headers,
            otlp_flush_interval,
            ..
        }) = &cli.command
        else {
            panic!("expected the serve subcommand");
        };
        assert_eq!(
            otlp_endpoint.as_deref(),
            Some("http://127.0.0.1:4318"),
            "the endpoint lands verbatim"
        );
        assert_eq!(
            otlp_headers.as_deref(),
            Some("authorization=secret:OTLP_AUTH"),
            "the headers spec rides RAW (parsed once in serve::run)"
        );
        assert_eq!(*otlp_flush_interval, Some(30));

        let bare = Cli::try_parse_from(["hekma", "serve"]).expect("bare serve parses");
        let Some(Commands::Serve { otlp_endpoint, .. }) = &bare.command else {
            panic!("expected the serve subcommand");
        };
        assert_eq!(
            *otlp_endpoint, None,
            "no --otlp-endpoint parses as None — the exporter is ABSENT by default"
        );

        match Cli::try_parse_from(["hekma", "serve", "--otlp-headers", "a=b"]) {
            Ok(_) => panic!("--otlp-headers without --otlp-endpoint must be refused"),
            Err(err) => assert!(
                err.use_stderr(),
                "half-configured export is a usage error (the exporter never half-exists)"
            ),
        }
        match Cli::try_parse_from([
            "hekma",
            "serve",
            "--otlp-endpoint",
            "http://h",
            "--otlp-flush-interval",
            "0",
        ]) {
            Ok(_) => panic!("an out-of-bounds flush interval must be a parse refusal"),
            Err(err) => assert!(err.use_stderr(), "the clap range refuses 0"),
        }
    }
}
