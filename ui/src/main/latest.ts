// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

/** Runs `work` when asked, one at a time and at most every `gap` ms; what is asked for meanwhile
 *  becomes one more run after it, so the last state always arrives. */
export function createLatest(work: () => Promise<void>, gap: number): () => void {
  let running = false;
  let again = false;
  const ask = () => {
    if (running) {
      again = true;
      return;
    }
    running = true;
    void Promise.allSettled([work(), new Promise((resolve) => setTimeout(resolve, gap))]).then(() => {
      running = false;
      if (again) {
        again = false;
        ask();
      }
    });
  };
  return ask;
}
