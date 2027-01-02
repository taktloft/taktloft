// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The types of handbook-index.mjs, for vite.config.ts and the unit tests.

import type { HandbookIndex } from "../src/search/handbook";
import type { Plugin } from "vite";

export function anchor(text: string, used: Map<string, number>): string;
export function readPage(source: string): {
  title: string;
  description: string;
  order: number;
  headings: [string, string][];
};
export function readHandbookIndex(dir?: string, files?: string[]): HandbookIndex;
export function handbookIndexPlugin(): Plugin;
