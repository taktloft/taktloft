// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The handbook's index, made when the UI is built (ui/plugins/handbook-index.mjs).
declare module "virtual:handbook-index" {
  const index: import("./handbook").HandbookIndex;
  export default index;
}
