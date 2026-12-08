// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The elements of index.html that main.ts and its parts work with.

export const canvas = document.getElementById("score") as HTMLCanvasElement;
export const status = document.getElementById("status")!;
export const engineStatus = document.getElementById("engine-status")!;
export const latencyStatus = document.getElementById("latency")!;
export const themeButton = document.getElementById("theme") as HTMLButtonElement;
export const undoButton = document.getElementById("undo") as HTMLButtonElement;
export const redoButton = document.getElementById("redo") as HTMLButtonElement;
export const zoomIn = document.getElementById("zoom-in") as HTMLButtonElement;
export const zoomOut = document.getElementById("zoom-out") as HTMLButtonElement;
export const titleElement = document.getElementById("title")!;
export const backButton = document.getElementById("back") as HTMLButtonElement;
export const playButton = document.getElementById("play") as HTMLButtonElement;
export const stopButton = document.getElementById("stop") as HTMLButtonElement;
export const speedSelect = document.getElementById("speed") as HTMLSelectElement;
export const metronomeBox = document.getElementById("metronome") as HTMLInputElement;
export const metronomeVolume = document.getElementById("metronome-volume") as HTMLInputElement;
export const countInBox = document.getElementById("count-in") as HTMLInputElement;
export const loopButton = document.getElementById("loop") as HTMLButtonElement;
export const playbackStatus = document.getElementById("playback")!;
export const pageViewButton = document.getElementById("page-view") as HTMLButtonElement;
export const message = document.getElementById("message")!;
export const messageText = document.getElementById("message-text")!;
export const messageClose = document.getElementById("message-close") as HTMLButtonElement;
export const dropOverlay = document.getElementById("drop-overlay")!;
export const saveButton = document.getElementById("save") as HTMLButtonElement;
export const saveAsButton = document.getElementById("save-as") as HTMLButtonElement;
export const exportAudioButton = document.getElementById("export-audio") as HTMLButtonElement;
export const zoomLevel = document.getElementById("zoom-level")!;
