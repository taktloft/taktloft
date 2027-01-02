// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The pages write an installer's name without its version (`Taktloft_…_amd64.deb`). In the
// handbook of a release this integration puts the version in, so a command can be copied as it
// is (#958). It only looks at code.
import { fillVersion } from "../lib/downloads.mjs";

export default function installerNames(version) {
  const visit = (node, ctx) => {
    const value = fillVersion(node.value, version);
    if (value !== node.value) ctx.setProperty(node, "value", value);
  };
  return {
    name: "taktloft-installer-names",
    hooks: {
      "astro:config:setup": ({ config }) => {
        if (!version) return;
        config.markdown.processor.options.mdastPlugins.push({
          name: "taktloft-installer-names",
          inlineCode: visit,
          code: visit,
        });
      },
    },
  };
}
