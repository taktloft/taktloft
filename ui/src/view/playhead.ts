// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The playhead: drawing it, and the camera following it.

import { ROLE_PLAYHEAD } from "../renderer";
import { ViewScroll } from "./scroll";

export abstract class ViewPlayhead extends ViewScroll {
  protected drawPlayhead(): void {
    const k = this.isPage ? this.systemOf(this.playheadBar) : 0;
    const staves = this.stavesOf(k);
    if (this.playhead === null || staves.length === 0) return;
    const first = staves[0];
    const last = staves[staves.length - 1];
    const top = first.top - 2;
    const bottom = last.top + (last.lines - 1) * last.lineSpacing + 2;
    if (!this.isPage) {
      this.overlay.push(this.playhead, top, this.playhead, bottom, 0.22, ROLE_PLAYHEAD);
      return;
    }
    const y = this.systemTop(k);
    const x = this.systemLeft(k) + this.playhead;
    this.overlay.push(x, y + top, x, y + bottom, 0.22, ROLE_PLAYHEAD);
  }

  /** Playback is at `x` staff spaces from the start of the system of master bar `bar`. */
  setPlayhead(x: number, bar: number): void {
    // Playback (re)started: the view follows it again.
    if (this.playhead === null) {
      this.following = true;
      this.followedSystem = null;
    }
    this.playhead = x;
    this.playheadBar = bar;
  }

  /** The user scrolled (issue #331): during playback the view stops following the playhead
   * only when the scroll took it away from the playhead, so that following would pull the
   * camera back: in the horizontal view a sideways scroll past it (a scroll up or down to
   * another instrument never does), in the page view a scroll that leaves the playing system
   * out of view. */
  userScrolled(): void {
    if (this.playhead === null || !this.following || !this.playheadAway()) return;
    this.following = false;
    this.requestDraw();
  }

  /** Follows the playhead again and scrolls to it at once (the "Follow playback" button). */
  followAgain(): void {
    this.following = true;
    if (this.playhead === null) return;
    if (this.isPage) {
      this.followedSystem = this.systemOf(this.playheadBar);
      if (this.paper) {
        this.revealSystem(this.followedSystem, this.systemLeft(this.followedSystem) + this.playhead);
        this.requestDraw();
        return;
      }
      this.y = Math.max(0, this.systemTop(this.followedSystem) - 3);
      this.clampScroll();
    } else {
      this.x = this.playhead - this.widthInStaffSpaces * 0.2;
      this.cursorFollowed = false;
    }
    this.requestDraw();
  }

  /** Whether the playhead is on screen (false when stopped). */
  playheadInView(): boolean {
    if (this.playhead === null) return false;
    const visible = this.canvas.clientHeight / this.scale;
    if (this.isPage) {
      const k = this.systemOf(this.playheadBar);
      const top = this.systemTop(k);
      if (this.paper) {
        const x = this.systemLeft(k) + this.playhead;
        if (x < this.x || x > this.x + this.widthInStaffSpaces) return false;
      }
      return top + this.systemHeight(k) > this.y && top < this.y + visible;
    }
    return this.playhead >= this.x && this.playhead <= this.x + this.widthInStaffSpaces;
  }

  /** Whether following would move the camera to the playhead now: in the horizontal view
   * when it is left of the view or past 85 % of its width, in the page view when the
   * playing system is out of view. */
  private playheadAway(): boolean {
    if (this.playhead === null) return false;
    if (this.isPage) return !this.playheadInView();
    const width = this.widthInStaffSpaces;
    return this.playhead > this.x + width * 0.85 || this.playhead < this.x;
  }

  /** How far into system `to` the camera is when it shows the staves it shows in `from` now. */
  private sameStaves(from: number, to: number): number {
    const into = this.y - this.systemTop(from);
    const [old, next] = [this.stavesOf(from), this.stavesOf(to)];
    // The first staff that is wholly in view keeps its place.
    const k = Math.max(0, old.findIndex((staff) => staff.top >= into));
    return into + (next[k]?.top ?? 0) - (old[k]?.top ?? 0);
  }

  /** Scrolls so the playhead stays in view: when it nears the right edge (or is out of
   * view), it moves to a fifth of the width from the left. Not while the user has scrolled
   * away (`following` is off). */
  followPlayhead(): void {
    if (this.playhead === null || !this.following) return;
    if (this.isPage) {
      // When the music reaches another system and it isn't wholly in view, the camera moves
      // on to it, as far into it as the user had scrolled into the last one (the same
      // instruments stay in view in a system taller than the screen); a system that fits
      // starts near the top. Inside a system the user's scrolling is left alone.
      const system = this.systemOf(this.playheadBar);
      if (this.paper) {
        // The next system, or the next part of one wider than the view.
        if (system === this.followedSystem && this.playheadInView()) return;
        this.followedSystem = system;
        this.revealSystem(system, this.systemLeft(system) + this.playhead);
        this.fetchMissing();
        return;
      }
      const top = this.systemTop(system);
      const height = this.systemHeight(system);
      const visible = this.canvas.clientHeight / this.scale;
      const previous = this.followedSystem;
      const outside = top + height <= this.y || top >= this.y + visible;
      if (system === previous && !outside) return;
      this.followedSystem = system;
      if (!outside && top >= this.y && top + height <= this.y + visible) return;
      const into = previous === null || previous === system ? -3 : this.sameStaves(previous, system);
      this.y = Math.max(0, top + Math.min(Math.max(into, -3), Math.max(-3, height - visible + 3)));
      this.clampScroll();
      this.fetchMissing();
      return;
    }
    const width = this.widthInStaffSpaces;
    if (this.playhead > this.x + width * 0.85 || this.playhead < this.x) {
      this.x = this.playhead - width * 0.2;
      this.cursorFollowed = false;
    }
  }
}
