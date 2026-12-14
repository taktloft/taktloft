// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The handbook's pages link to each other with root-absolute paths (`/how-to/lyrics/`), so they
// read the same in the source and on the site root. Astro doesn't add the `base` to a link
// written in Markdown, and every version of the handbook lives under one (`/v1.2.3/`, `/next/`,
// #594). This integration adds a Markdown (Sätteri) plugin that puts the base in front of every
// root-absolute link and image path in the content.
//
// It has to come before `starlight()` in the integrations: starlight-links-validator appends its
// own plugin to the same list when the config is set up, and checks the links with the base.

const needsBase = (value, base) =>
  typeof value === "string" &&
  value.startsWith("/") &&
  !value.startsWith("//") &&
  value !== base &&
  !value.startsWith(`${base}/`);

function plugin(base) {
  const prefix = (node, ctx, key) => {
    const value = node.properties?.[key];
    if (needsBase(value, base)) ctx.setProperty(node, key, base + value);
  };
  return {
    name: "taktloft-base-links",
    element: {
      filter: ["a", "img"],
      visit(node, ctx) {
        prefix(node, ctx, node.tagName === "a" ? "href" : "src");
      },
    },
    // Starlight components in MDX pages (`<LinkCard href="/…">`).
    mdxJsxFlowElement: { filter: [], visit: (node, ctx) => prefixAttribute(node, ctx, base) },
  };
}

function prefixAttribute(node, ctx, base) {
  for (const attribute of node.attributes ?? []) {
    if (attribute.type === "mdxJsxAttribute" && attribute.name === "href" && needsBase(attribute.value, base)) {
      ctx.setProperty(node, "href", base + attribute.value);
    }
  }
}

export default function baseLinks(base) {
  return {
    name: "taktloft-base-links",
    hooks: {
      "astro:config:setup": ({ config }) => {
        if (!base) return;
        config.markdown.processor.options.hastPlugins.push(plugin(base));
      },
    },
  };
}
