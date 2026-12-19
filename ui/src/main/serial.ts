// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Requests that must run one after the other, such as bringing another song to the front
// (#684): one made while another runs, or before the window is ready, waits its turn instead of
// being dropped.

/** Runs each task once `ready` has settled and every task given before it has finished
 * (fulfilled or failed); its result (or error) goes to its caller alone. */
export function createSerial(ready: Promise<unknown> = Promise.resolve()) {
  let last: Promise<unknown> = ready;
  return {
    run<T>(task: () => Promise<T>): Promise<T> {
      const result = last.then(task, task);
      // The next task waits for this one whatever its outcome.
      last = result.catch(() => undefined);
      return result;
    },
  };
}
