import { remarkMdxMermaid } from 'fumadocs-core/mdx-plugins';
import { defineConfig } from 'fumadocs-mdx/config';

export default defineConfig({
  // fumadocs-core's official converter: mermaid fences compile to
  // `<Mermaid chart="…" />`, rendered client-side by the component mapped
  // in components/mdx.tsx (docs/components/mermaid.tsx).
  mdxOptions: {
    remarkPlugins: [remarkMdxMermaid],
  },
});
