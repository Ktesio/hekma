import { loader } from 'fumadocs-core/source';
import { defineDocs } from 'fumadocs-mdx/macro';

const docs = defineDocs({
  dir: '.',
  docs: {
    async: false,
    files: [
      'README.md',
      'get-started.md',
      'installation.md',
      'migration.md',
      'troubleshooting.md',
      'runs.md',
      'policies.md',
      'run-keys.md',
      'attach.md',
      'commands.md',
      'output.md',
      'control-api.md',
      'hosting.md',
      'telemetry.md',
      'manifest.md',
      'adapter-contract.md',
      'embedding.md',
      'governance.md',
      'lockfile.md',
      'architecture.md',
      'agents.md',
      'agents-in-ci.md',
      'adapters.md',
      'adapters/hermes.md',
      'adapters/opencode.md',
      'adapters/copilot-cli.md',
      'adapters/claude-code.md',
      'adapters/gemini-cli.md',
      'adapters/cursor-cli.md',
      'adapters/goose.md',
      'adapters/codex.md',
      'adapters/crush.md',
      'adapters/aider.md',
      'design/metering-agents-you-dont-control.md',
      'testing.md',
      'contributing.md',
      'release-process.md',
      'github-project-sync.md',
      'github-repository-audit-checklist.md',
      'RELEASE_NOTES.md',
    ],
  },
  meta: {
    files: ['meta.json'],
  },
});

export const source = loader({
  baseUrl: '/',
  source: docs.toFumadocsSource(),
  slugs(file) {
    if (file.path === 'README.md') {
      return [];
    }

    if (file.path === 'RELEASE_NOTES.md') {
      return ['release-notes'];
    }

    return undefined;
  },
});
