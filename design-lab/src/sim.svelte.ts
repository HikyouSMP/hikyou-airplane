// Time-axis scenarios. The lab judges motion, waiting and failure, not only still frames.
import { GROUPS, type SampleGroup } from "./samples";

export type Phase = "idle" | "waking" | "syncing" | "launching" | "ingame" | "offline" | "error";

export interface Scenario { id: string; label: string; detail: string }

export const SCENARIOS: Scenario[] = [
  { id: "quiet", label: "誰もいない", detail: "開いたが、どこにも人がいない" },
  { id: "arrive", label: "友達が入ってくる", detail: "見ている間に一人ずつ入ってくる" },
  { id: "join", label: "入る（うまくいく）", detail: "押してから遊べるまでの全部" },
  { id: "offline", label: "途中でネットが切れる", detail: "Mod をそろえている途中で切れて、戻る" },
  { id: "port", label: "開けない", detail: "ほかのアプリがポートを使っている" },
  { id: "guard", label: "仲間がいるのに止める", detail: "止めると仲間が追い出される場面" },
];

const clone = (): SampleGroup[] => GROUPS.map((g) => ({ ...g, present: [...g.present] }));

export class Sim {
  groups = $state<SampleGroup[]>(clone());
  selected = $state("village");
  phase = $state<Phase>("idle");
  progress = $state(0);
  scenario = $state<string | null>(null);
  hosting = $state(false);
  private run = 0;

  get group(): SampleGroup {
    return this.groups.find((g) => g.id === this.selected) ?? this.groups[0];
  }

  reset() {
    this.run++;
    this.groups = clone();
    this.phase = "idle";
    this.progress = 0;
    this.hosting = false;
  }

  select(id: string) {
    if (this.phase !== "idle" && this.phase !== "ingame") return;
    this.selected = id;
  }

  private wait(ms: number, token: number): Promise<boolean> {
    return new Promise((resolve) => setTimeout(() => resolve(this.run === token), ms));
  }

  /** Animates progress from its current value to `to` over `ms`; stops early if the run is replaced. */
  private async advance(to: number, ms: number, token: number): Promise<boolean> {
    const from = this.progress;
    const start = performance.now();
    while (this.run === token) {
      const t = Math.min(1, (performance.now() - start) / ms);
      this.progress = from + (to - from) * t;
      if (t >= 1) return true;
      await new Promise((r) => requestAnimationFrame(r));
    }
    return false;
  }

  private arrive(id: string) {
    const g = this.group;
    if (!g.present.includes(id)) g.present = [...g.present, id];
  }

  async play(id: string) {
    this.reset();
    const token = this.run;
    this.scenario = id;
    switch (id) {
      case "quiet":
        this.selected = "cabin";
        return;
      case "arrive":
        this.selected = "village";
        this.group.present = [];
        if (!(await this.wait(1200, token))) return;
        this.arrive("yu");
        if (!(await this.wait(1600, token))) return;
        this.arrive("sora");
        if (!(await this.wait(2000, token))) return;
        this.arrive("kaito");
        return;
      case "join":
      case "offline":
      case "port":
        this.selected = "village";
        await this.join(token, id);
        return;
      case "guard":
        this.selected = "village";
        this.phase = "ingame";
        this.hosting = true;
        this.progress = 1;
        this.arrive("me");
        return;
    }
  }

  /** The join flow: open the world, line up Mods, launch the game. */
  async join(token = ++this.run, variant = "join") {
    this.phase = "waking";
    this.progress = 0;
    if (!(await this.advance(0.22, 1500, token))) return;
    if (variant === "port") { this.phase = "error"; return; }
    this.phase = "syncing";
    if (variant === "offline") {
      if (!(await this.advance(0.46, 1400, token))) return;
      this.phase = "offline";
      if (!(await this.wait(3200, token))) return;
      this.phase = "syncing";
    }
    if (!(await this.advance(0.82, 2200, token))) return;
    this.phase = "launching";
    if (!(await this.advance(1, 1300, token))) return;
    this.phase = "ingame";
    this.hosting = true;
    this.arrive("me");
  }

  startJoin() {
    if (this.phase !== "idle") return;
    this.scenario = "join";
    void this.join();
  }

  retryOtherPort() {
    if (this.phase !== "error") return;
    this.progress = 0.22;
    const token = ++this.run;
    void (async () => {
      this.phase = "syncing";
      if (!(await this.advance(0.82, 2000, token))) return;
      this.phase = "launching";
      if (!(await this.advance(1, 1200, token))) return;
      this.phase = "ingame";
      this.hosting = true;
      this.arrive("me");
    })();
  }

  dismissError() {
    this.run++;
    this.phase = "idle";
    this.progress = 0;
  }

  stopWorld() {
    this.run++;
    this.phase = "idle";
    this.progress = 0;
    this.hosting = false;
    this.group.present = [];
  }
}
