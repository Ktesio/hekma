//! `hekma agent kinds [--json]`: what `hekma agent register` accepts. The
//! built-in kinds, the Adapter Gallery's agents for the `acp` kind with the
//! command each needs, and which of those commands this machine has.
//!
//! [`ACP_AGENTS`] is the one list: this command, `register --help`, the
//! unknown-kind hint and the adapter gallery (`docs/adapters/`) are held to it
//! by the tests below. It never starts a host and runs no agent: "on PATH"
//! means a file of that name was found, not that it works.

use serde::Serialize;

use super::self_update::command_on_path;
use crate::ui;

/// The `--json` document's schema version (D12).
const KINDS_SCHEMA_VERSION: u32 = 1;

/// How far an agent has been driven under Hekma (the gallery's evidence).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Tested {
    /// A real prompt was answered (`run-verified`).
    Yes,
    /// It launched and shook hands; no prompt was answered.
    StartOnly,
    /// From its own documentation; never run here (`characterized`).
    No,
}

impl Tested {
    fn cell(self) -> &'static str {
        match self {
            Tested::Yes => "yes",
            Tested::StartOnly => "start only",
            Tested::No => "not yet",
        }
    }
}

/// An agent that runs under `--kind acp`.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct AcpAgent {
    /// The gallery page's name (`docs/adapters/<id>.md`).
    pub(crate) id: &'static str,
    /// The name people call it by.
    pub(crate) name: &'static str,
    /// `--command`.
    pub(crate) command: &'static str,
    /// `--args`, empty when it needs none.
    pub(crate) args: &'static str,
    pub(crate) tested: Tested,
    /// The command is a third-party adapter, not the agent itself.
    pub(crate) third_party_adapter: bool,
    /// The agent's own executable, where that is not `command`: it does not
    /// speak ACP, so giving it as `--command` cannot work.
    #[serde(skip)]
    own_command: Option<&'static str>,
}

const fn agent(
    id: &'static str,
    name: &'static str,
    command: &'static str,
    args: &'static str,
    tested: Tested,
) -> AcpAgent {
    AcpAgent {
        id,
        name,
        command,
        args,
        tested,
        third_party_adapter: false,
        own_command: None,
    }
}

const fn adapted(agent: AcpAgent, own_command: &'static str) -> AcpAgent {
    AcpAgent {
        third_party_adapter: true,
        own_command: Some(own_command),
        ..agent
    }
}

/// The agents the gallery lists under `--kind acp`, best evidence first.
pub(crate) const ACP_AGENTS: &[AcpAgent] = &[
    agent("opencode", "opencode", "opencode", "acp", Tested::Yes),
    agent(
        "copilot-cli",
        "GitHub Copilot CLI",
        "copilot",
        "--acp",
        Tested::Yes,
    ),
    agent("hermes", "Hermes Agent", "hermes-acp", "", Tested::Yes),
    adapted(
        agent(
            "claude-code",
            "Claude Code",
            "claude-agent-acp",
            "",
            Tested::Yes,
        ),
        "claude",
    ),
    agent(
        "gemini-cli",
        "Gemini CLI",
        "gemini",
        "--acp",
        Tested::StartOnly,
    ),
    agent("cursor-cli", "Cursor CLI", "agent", "acp", Tested::No),
    agent("goose", "goose", "goose", "acp", Tested::No),
    adapted(
        agent("codex", "Codex", "codex-acp", "", Tested::No),
        "codex",
    ),
    adapted(
        agent("crush", "Crush", "crush-acp", "", Tested::No),
        "crush",
    ),
];

impl AcpAgent {
    /// The whole command that registers it as `name`.
    pub(crate) fn register_command(&self, name: &str) -> String {
        let mut line = format!("hekma agent register {name} --command {}", self.command);
        if !self.args.is_empty() {
            line.push_str(" --args ");
            line.push_str(self.args);
        }
        line
    }
}

/// The agent a mistaken `--kind` most likely meant: its id (with or without
/// `-cli`), its command, or its own executable (`--kind claude`).
pub(crate) fn meant_by_kind(kind: &str) -> Option<&'static AcpAgent> {
    let kind = kind.to_ascii_lowercase();
    ACP_AGENTS.iter().find(|agent| {
        agent.id == kind
            || agent.id.strip_suffix("-cli") == Some(kind.as_str())
            || agent.command == kind
            || agent.own_command == Some(kind.as_str())
    })
}

/// The agent whose own executable was given as `--command`, where that
/// executable does not speak ACP. Reads the file name, so a full path counts.
pub(crate) fn needs_an_adapter(command: &str) -> Option<&'static AcpAgent> {
    let file = std::path::Path::new(command).file_stem()?.to_str()?;
    ACP_AGENTS
        .iter()
        .find(|agent| agent.own_command == Some(file))
}

/// What a built-in kind is, for the listing.
fn describe(kind: &str) -> &'static str {
    match kind {
        "acp" => "Any Agent Client Protocol agent; name it with --command",
        "claude" => "Claude Code CLI native adapter (stream-json, zero external adapter)",
        "hermes" => "The Hermes gateway. Deprecated: use --command hermes-acp",
        "mock" => "A fixture for trying out commands; it cannot be started",
        _ => "—",
    }
}

#[derive(Serialize)]
struct KindRow {
    kind: &'static str,
    summary: &'static str,
}

#[derive(Serialize)]
struct AgentRow {
    #[serde(flatten)]
    agent: AcpAgent,
    /// A file of that name is on this command's `PATH`.
    on_path: bool,
}

/// `hekma agent kinds --json` (schema v1).
#[derive(Serialize)]
struct KindsDocument {
    schema_version: u32,
    kinds: Vec<KindRow>,
    acp_agents: Vec<AgentRow>,
}

fn document(on_path: impl Fn(&str) -> bool) -> KindsDocument {
    KindsDocument {
        schema_version: KINDS_SCHEMA_VERSION,
        kinds: hekma_engine::NATIVE_KINDS
            .iter()
            .map(|kind| KindRow {
                kind,
                summary: describe(kind),
            })
            .collect(),
        acp_agents: ACP_AGENTS
            .iter()
            .map(|agent| AgentRow {
                agent: *agent,
                on_path: on_path(agent.command),
            })
            .collect(),
    }
}

/// `hekma agent kinds [--json]`.
pub fn run(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let document = document(command_on_path);
    if json {
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    let rows: Vec<Vec<ui::TableCell>> = document
        .kinds
        .iter()
        .map(|row| {
            vec![
                ui::TableCell::skill(row.kind),
                ui::TableCell::plain(row.summary),
            ]
        })
        .collect();
    ui::print_table(
        "Built-in kinds (--kind)",
        &[
            ui::TableColumn::new("Kind", 6, 10),
            ui::TableColumn::flexible("What it is", 20),
        ],
        &rows,
    );
    println!();
    let rows: Vec<Vec<ui::TableCell>> = document
        .acp_agents
        .iter()
        .map(|row| {
            vec![
                ui::TableCell::skill(row.agent.name),
                ui::TableCell::plain(row.agent.command),
                ui::TableCell::plain(if row.agent.args.is_empty() {
                    "—"
                } else {
                    row.agent.args
                }),
                ui::TableCell::plain(if row.on_path { "yes" } else { "—" }),
                ui::TableCell::plain(row.agent.tested.cell()),
            ]
        })
        .collect();
    ui::print_table(
        "Agents for the acp kind",
        &[
            ui::TableColumn::new("Agent", 10, 20),
            ui::TableColumn::new("--command", 10, 18),
            ui::TableColumn::new("--args", 6, 8),
            ui::TableColumn::new("On PATH", 7, 7),
            ui::TableColumn::new("Tested", 7, 10),
        ],
        &rows,
    );
    let adapters: Vec<&str> = ACP_AGENTS
        .iter()
        .filter(|agent| agent.third_party_adapter)
        .map(|agent| agent.name)
        .collect();
    ui::note(format!(
        "{} do not speak ACP themselves: their command is a third-party adapter you install \
         and vet yourself.",
        adapters.join(", ")
    ));
    ui::next_hint(&example(&document).register_command("my-agent"));
    Ok(())
}

/// The agent the closing hint registers: one this machine has, when it has one.
fn example(document: &KindsDocument) -> AcpAgent {
    document
        .acp_agents
        .iter()
        .find(|row| row.on_path)
        .map_or(ACP_AGENTS[0], |row| row.agent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gallery(id: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/adapters")
            .join(format!("{id}.md"));
        std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
    }

    #[test]
    fn every_agent_is_registered_by_its_gallery_page_with_the_same_command() {
        for agent in ACP_AGENTS {
            let page = gallery(agent.id);
            let line = agent.register_command(&format!("my-{}", page_name(agent.id)));
            assert!(page.contains(&line), "{}: no `{line}`", agent.id);
        }
    }

    /// The instance name each page uses.
    fn page_name(id: &str) -> &str {
        id.strip_suffix("-cli").unwrap_or(id)
    }

    #[test]
    fn the_evidence_is_the_gallery_index_s() {
        let index = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/adapters.md"),
        )
        .unwrap();
        for agent in ACP_AGENTS {
            let row = index
                .lines()
                .find(|line| line.contains(&format!("(adapters/{}.md)", agent.id)))
                .unwrap_or_else(|| panic!("{} has no index row", agent.id));
            let class = row.trim_end_matches('|').rsplit('|').next().unwrap();
            let expected = match agent.tested {
                Tested::Yes => "`run-verified`",
                Tested::StartOnly => "`characterized` (launch",
                Tested::No => "`characterized`",
            };
            assert!(class.trim().starts_with(expected), "{}: {class}", agent.id);
            assert_eq!(
                row.contains("third-party adapter"),
                agent.third_party_adapter,
                "{}",
                agent.id
            );
        }
    }

    #[test]
    fn a_mistaken_kind_finds_the_agent_it_meant() {
        for (kind, id) in [
            ("opencode", "opencode"),
            ("claude", "claude-code"),
            ("Claude-Code", "claude-code"),
            ("copilot", "copilot-cli"),
            ("cursor", "cursor-cli"),
            ("codex", "codex"),
        ] {
            assert_eq!(meant_by_kind(kind).map(|agent| agent.id), Some(id));
        }
        assert!(meant_by_kind("nope").is_none());
    }

    #[test]
    fn an_agent_s_own_executable_is_told_from_its_adapter() {
        assert_eq!(needs_an_adapter("claude").unwrap().id, "claude-code");
        assert_eq!(
            needs_an_adapter("/opt/homebrew/bin/codex").unwrap().id,
            "codex"
        );
        assert!(needs_an_adapter("claude-agent-acp").is_none());
        assert!(needs_an_adapter("opencode").is_none());
        assert!(needs_an_adapter("").is_none());
    }

    #[test]
    fn the_document_lists_every_kind_and_agent() {
        let document = document(|command| command == "opencode");
        let value = serde_json::to_value(&document).unwrap();
        assert_eq!(value["schema_version"], 1);
        assert_eq!(
            value["kinds"].as_array().unwrap().len(),
            hekma_engine::NATIVE_KINDS.len()
        );
        assert_eq!(
            value["acp_agents"][0],
            serde_json::json!({
                "id": "opencode", "name": "opencode", "command": "opencode", "args": "acp",
                "tested": "yes", "third_party_adapter": false, "on_path": true
            })
        );
        assert_eq!(value["acp_agents"][3]["on_path"], false);
        for kind in hekma_engine::NATIVE_KINDS {
            assert_ne!(describe(kind), "—", "{kind} needs a description");
        }
        assert_eq!(describe("another"), "—");
    }

    #[test]
    fn the_hint_names_an_agent_this_machine_has() {
        assert_eq!(example(&document(|command| command == "goose")).id, "goose");
        assert_eq!(example(&document(|_| false)).id, ACP_AGENTS[0].id);
    }
}
