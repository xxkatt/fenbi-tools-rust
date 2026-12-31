import * as React from "react";

export type PauseReason = "manual" | "away" | "idle";

export const SLEEP_JUMP_THRESHOLD_MS = 15_000;
export const SHORT_AWAY_THRESHOLD_MS = 30_000;
export const IDLE_TIMEOUT_MS = 10 * 60 * 1000;

export interface StudyTimerEngineOptions {
  sleepJumpThresholdMs?: number;
  shortAwayThresholdMs?: number;
  idleTimeoutMs?: number;
}

export interface UseStudyTimerOptions extends StudyTimerEngineOptions {
  disguised?: boolean;
}

export interface StudyTimer {
  elapsedSeconds: number;
  isStarted: boolean;
  isRunning: boolean;
  isPaused: boolean;
  pauseReason: PauseReason | null;
  getElapsedSeconds: () => number;
  consumeAnswerSeconds: () => number;
  resetAnswerTimer: () => void;
  start: () => void;
  pause: () => void;
  resume: () => void;
  destroy: () => void;
}

export const formatStudyTime = (elapsedSeconds: number) => {
  const safeSeconds = Math.max(0, Math.floor(elapsedSeconds));
  const hours = Math.floor(safeSeconds / 3600);
  const minutes = Math.floor((safeSeconds % 3600) / 60);
  const seconds = safeSeconds % 60;

  return [hours, minutes, seconds]
    .map((value) => String(value).padStart(2, "0"))
    .join(":");
};

export class StudyTimerEngine {
  private readonly sleepJumpThresholdMs: number;
  private readonly shortAwayThresholdMs: number;
  private readonly idleTimeoutMs: number;

  private started = false;
  private elapsedMs = 0;
  private activeStartedAt: number | null = null;
  private lastTickAt: number | null = null;
  private lastActivityAt: number | null = null;
  private lastAnswerElapsedMs = 0;
  private reason: PauseReason | null = null;
  private disguised = false;
  private hidden = false;
  private hiddenPausedAt: number | null = null;

  constructor(options: StudyTimerEngineOptions = {}) {
    this.sleepJumpThresholdMs =
      options.sleepJumpThresholdMs ?? SLEEP_JUMP_THRESHOLD_MS;
    this.shortAwayThresholdMs =
      options.shortAwayThresholdMs ?? SHORT_AWAY_THRESHOLD_MS;
    this.idleTimeoutMs = options.idleTimeoutMs ?? IDLE_TIMEOUT_MS;
  }

  get isStarted(): boolean {
    return this.started;
  }

  get isRunning(): boolean {
    return this.activeStartedAt !== null;
  }

  get isPaused(): boolean {
    return this.reason !== null;
  }

  get pauseReason(): PauseReason | null {
    return this.reason;
  }

  private shouldRun(): boolean {
    return this.started && this.reason === null && !this.disguised && !this.hidden;
  }

  private startActiveAt(now: number): void {
    if (this.activeStartedAt !== null || !this.shouldRun()) return;
    this.activeStartedAt = now;
    this.lastTickAt = now;
    this.lastActivityAt = now;
  }

  private stopActiveAt(stopAt: number): void {
    if (this.activeStartedAt === null) return;
    const clampedStop = Math.max(this.activeStartedAt, stopAt);
    this.elapsedMs += clampedStop - this.activeStartedAt;
    if (this.lastAnswerElapsedMs > this.elapsedMs) {
      this.lastAnswerElapsedMs = this.elapsedMs;
    }
    this.activeStartedAt = null;
    this.lastTickAt = null;
    this.lastActivityAt = null;
  }

  private checkSleepOrIdle(now: number): boolean {
    if (this.activeStartedAt === null) return false;

    if (
      this.lastTickAt !== null &&
      now - this.lastTickAt > this.sleepJumpThresholdMs
    ) {
      const stopAt =
        this.lastActivityAt !== null &&
        this.lastTickAt - this.lastActivityAt >= this.idleTimeoutMs
          ? this.lastActivityAt
          : this.lastTickAt;
      this.stopActiveAt(stopAt);
      this.reason = "away";
      return true;
    }

    if (
      this.lastActivityAt !== null &&
      now - this.lastActivityAt >= this.idleTimeoutMs
    ) {
      this.stopActiveAt(this.lastActivityAt);
      this.reason = "idle";
      return true;
    }

    return false;
  }

  needsImmediateCheck(now: number): boolean {
    if (this.activeStartedAt === null) return false;
    if (
      this.lastTickAt !== null &&
      now - this.lastTickAt > this.sleepJumpThresholdMs
    ) {
      return true;
    }
    if (
      this.lastActivityAt !== null &&
      now - this.lastActivityAt >= this.idleTimeoutMs
    ) {
      return true;
    }
    return false;
  }

  getCurrentElapsedMs(now: number): number {
    if (this.activeStartedAt === null) return this.elapsedMs;
    let effectiveNow = now;
    if (
      this.lastTickAt !== null &&
      now - this.lastTickAt > this.sleepJumpThresholdMs
    ) {
      effectiveNow =
        this.lastActivityAt !== null &&
        this.lastTickAt - this.lastActivityAt >= this.idleTimeoutMs
          ? this.lastActivityAt
          : this.lastTickAt;
    } else if (
      this.lastActivityAt !== null &&
      now - this.lastActivityAt >= this.idleTimeoutMs
    ) {
      effectiveNow = this.lastActivityAt;
    }
    return this.elapsedMs + Math.max(0, effectiveNow - this.activeStartedAt);
  }

  getElapsedSeconds(now: number): number {
    return Math.floor(this.getCurrentElapsedMs(now) / 1000);
  }

  start(now: number, hidden = this.hidden): void {
    if (this.started) return;
    this.started = true;
    this.hidden = hidden;
    this.reason = null;
    this.hiddenPausedAt = null;
    if (this.hidden) {
      if (!this.disguised) {
        this.hiddenPausedAt = now;
      }
      return;
    }
    this.startActiveAt(now);
  }

  tick(now: number): void {
    if (this.activeStartedAt === null) return;
    if (this.checkSleepOrIdle(now)) return;
    if (this.lastTickAt === null || now > this.lastTickAt) {
      this.lastTickAt = now;
    }
  }

  recordActivity(now: number): boolean {
    if (this.activeStartedAt === null) return false;
    if (this.checkSleepOrIdle(now)) return true;
    this.lastActivityAt = now;
    if (this.lastTickAt === null || now > this.lastTickAt) {
      this.lastTickAt = now;
    }
    return false;
  }

  consumeAnswerSeconds(now: number): number {
    if (this.activeStartedAt !== null) {
      if (!this.checkSleepOrIdle(now)) {
        this.lastActivityAt = now;
        if (this.lastTickAt === null || now > this.lastTickAt) {
          this.lastTickAt = now;
        }
      }
    }
    const currentMs = this.getCurrentElapsedMs(now);
    const deltaMs = Math.max(0, currentMs - this.lastAnswerElapsedMs);
    this.lastAnswerElapsedMs = currentMs;
    return Math.floor(deltaMs / 1000);
  }

  resetAnswerTimer(now: number): void {
    this.lastAnswerElapsedMs = this.getCurrentElapsedMs(now);
  }

  pauseManual(now: number): void {
    if (!this.started || this.reason !== null) return;
    if (this.activeStartedAt !== null) {
      if (this.checkSleepOrIdle(now)) return;
      this.stopActiveAt(now);
    }
    this.hiddenPausedAt = null;
    this.reason = "manual";
  }

  resume(now: number): void {
    if (!this.started || this.reason === null) return;
    this.reason = null;
    this.hiddenPausedAt = null;
    this.startActiveAt(now);
  }

  setDisguised(disguised: boolean, now: number): void {
    if (this.disguised === disguised) return;
    this.disguised = disguised;
    if (!this.started) return;

    if (disguised) {
      if (this.activeStartedAt !== null) {
        if (this.checkSleepOrIdle(now)) return;
        this.stopActiveAt(now);
      }
      return;
    }

    this.startActiveAt(now);
  }

  setVisibility(hidden: boolean, now: number): void {
    this.hidden = hidden;
    if (!this.started) return;

    if (hidden) {
      if (this.activeStartedAt !== null) {
        if (this.checkSleepOrIdle(now)) return;
        this.stopActiveAt(now);
        this.hiddenPausedAt = now;
      }
      return;
    }

    if (this.hiddenPausedAt !== null) {
      const awayMs = Math.max(0, now - this.hiddenPausedAt);
      this.hiddenPausedAt = null;
      if (this.reason === null) {
        if (awayMs >= this.shortAwayThresholdMs) {
          this.reason = "away";
        } else {
          this.startActiveAt(now);
        }
      }
      return;
    }

    this.startActiveAt(now);
  }

  destroy(): void {
    this.started = false;
    this.elapsedMs = 0;
    this.activeStartedAt = null;
    this.lastTickAt = null;
    this.lastActivityAt = null;
    this.lastAnswerElapsedMs = 0;
    this.reason = null;
    this.hiddenPausedAt = null;
  }
}

export const useStudyTimer = (
  options: UseStudyTimerOptions = {},
): StudyTimer => {
  const {
    disguised = false,
    sleepJumpThresholdMs,
    shortAwayThresholdMs,
    idleTimeoutMs,
  } = options;

  const engineRef = React.useRef<StudyTimerEngine | null>(null);
  if (engineRef.current === null) {
    engineRef.current = new StudyTimerEngine({
      sleepJumpThresholdMs,
      shortAwayThresholdMs,
      idleTimeoutMs,
    });
  }

  const [elapsedSeconds, setElapsedSeconds] = React.useState(0);
  const [isStarted, setIsStarted] = React.useState(false);
  const [isRunning, setIsRunning] = React.useState(false);
  const [pauseReason, setPauseReason] = React.useState<PauseReason | null>(
    null,
  );

  const syncState = React.useCallback(() => {
    const engine = engineRef.current!;
    const nextSeconds = engine.getElapsedSeconds(Date.now());
    setElapsedSeconds((prev) => (prev === nextSeconds ? prev : nextSeconds));
    setIsStarted((prev) => (prev === engine.isStarted ? prev : engine.isStarted));
    setIsRunning((prev) => (prev === engine.isRunning ? prev : engine.isRunning));
    setPauseReason((prev) =>
      prev === engine.pauseReason ? prev : engine.pauseReason,
    );
  }, []);

  React.useEffect(() => {
    engineRef.current!.setDisguised(disguised, Date.now());
    syncState();
  }, [disguised, syncState]);

  React.useEffect(() => {
    const handleVisibilityChange = () => {
      engineRef.current!.setVisibility(document.hidden, Date.now());
      syncState();
    };
    document.addEventListener("visibilitychange", handleVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    };
  }, [syncState]);

  React.useEffect(() => {
    if (!isRunning) return;

    const intervalId = setInterval(() => {
      engineRef.current!.tick(Date.now());
      syncState();
    }, 1000);

    let lastEventHandledAt = 0;
    const handleActivity = () => {
      const now = Date.now();
      const engine = engineRef.current!;
      if (
        lastEventHandledAt !== 0 &&
        now - lastEventHandledAt < 1000 &&
        !engine.needsImmediateCheck(now)
      ) {
        return;
      }
      lastEventHandledAt = now;
      if (engine.recordActivity(now)) {
        syncState();
      }
    };

    const passiveOptions: AddEventListenerOptions = { passive: true };
    const scrollOptions: AddEventListenerOptions = {
      capture: true,
      passive: true,
    };

    window.addEventListener("pointerdown", handleActivity, passiveOptions);
    window.addEventListener("pointermove", handleActivity, passiveOptions);
    window.addEventListener("keydown", handleActivity, passiveOptions);
    window.addEventListener("wheel", handleActivity, passiveOptions);
    window.addEventListener("touchstart", handleActivity, passiveOptions);
    document.addEventListener("scroll", handleActivity, scrollOptions);

    return () => {
      clearInterval(intervalId);
      window.removeEventListener("pointerdown", handleActivity, passiveOptions);
      window.removeEventListener("pointermove", handleActivity, passiveOptions);
      window.removeEventListener("keydown", handleActivity, passiveOptions);
      window.removeEventListener("wheel", handleActivity, passiveOptions);
      window.removeEventListener("touchstart", handleActivity, passiveOptions);
      document.removeEventListener("scroll", handleActivity, scrollOptions);
    };
  }, [isRunning, syncState]);

  const start = React.useCallback(() => {
    engineRef.current!.start(Date.now(), document.hidden);
    syncState();
  }, [syncState]);

  const pause = React.useCallback(() => {
    engineRef.current!.pauseManual(Date.now());
    syncState();
  }, [syncState]);

  const resume = React.useCallback(() => {
    engineRef.current!.resume(Date.now());
    syncState();
  }, [syncState]);

  const destroy = React.useCallback(() => {
    engineRef.current!.destroy();
    syncState();
  }, [syncState]);

  const getElapsedSeconds = React.useCallback(() => {
    return engineRef.current!.getElapsedSeconds(Date.now());
  }, []);

  const consumeAnswerSeconds = React.useCallback(() => {
    const seconds = engineRef.current!.consumeAnswerSeconds(Date.now());
    syncState();
    return seconds;
  }, [syncState]);

  const resetAnswerTimer = React.useCallback(() => {
    engineRef.current!.resetAnswerTimer(Date.now());
  }, []);

  React.useEffect(() => {
    return () => {
      engineRef.current?.destroy();
    };
  }, []);

  return {
    elapsedSeconds,
    isStarted,
    isRunning,
    isPaused: pauseReason !== null,
    pauseReason,
    getElapsedSeconds,
    consumeAnswerSeconds,
    resetAnswerTimer,
    start,
    pause,
    resume,
    destroy,
  };
};
