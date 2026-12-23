import { expect, test } from "bun:test";
import { createRoom } from "../design-lab/src/return/model.ts";

test("a friend can return without reusing the invitation", () => {
  const lab = createRoom();
  lab.act("guest", "enter", 0, true);
  expect(lab.read("guest", 10_000, true).stage).toBe("outside");
  lab.act("host", "enter", 10_000);
  expect(lab.invite(10_001)).toBe(false);
  expect(lab.read("host", 10_851).world).toBe("open");
  expect(lab.read("host", 10_851).stage).toBe("entering");
  expect(lab.invite(12_200)).toBe(true);
  lab.act("guest", "enter", 12_200, true);
  expect(lab.read("guest", 12_201).guestSaved).toBe(false);
  expect(lab.read("guest", 14_400, true).stage).toBe("inside");
  lab.act("guest", "leave", 14_500);
  expect(lab.read("guest", 14_501).client).toBe("parked");
  lab.act("guest", "enter", 14_600);
  expect(lab.read("guest", 15_300).stage).toBe("inside");
});

test("eviction changes the route, not the entry attempt; cancellation is final", () => {
  const lab = createRoom();
  lab.act("host", "enter", 0);
  lab.read("host", 3000);
  lab.act("host", "leave", 3001);
  lab.act("host", "enter", 3100);
  lab.act("host", "evict", 3200);
  lab.act("host", "enter", 3210);
  expect(lab.read("host", 3700)).toMatchObject({ stage: "entering", attempts: 2, client: "evicted" });
  lab.act("host", "cancel", 3750);
  expect(lab.read("host", 6500)).toMatchObject({ stage: "outside", attempts: 2, world: "open" });
  lab.act("host", "quit", 6600);
  expect(lab.read("host", 6601)).toMatchObject({ client: "cold", guestSaved: true });
});

test("loss of host does not fabricate arrival or erase a saved place", () => {
  const lab = createRoom();
  lab.act("host", "enter", 0);
  expect(lab.invite(2500)).toBe(true);
  lab.act("guest", "enter", 2501, true);
  lab.read("guest", 5000, true);
  lab.act("guest", "leave", 5001);
  lab.act("guest", "enter", 5100);
  lab.act("host", "disconnect", 5200);
  expect(lab.read("guest", 8000)).toMatchObject({ known: true, stage: "unavailable", hostDevice: false, present: [] });
  lab.act("guest", "enter", 8001);
  expect(lab.read("guest", 9000).stage).toBe("unavailable");
});

test("a failed resume falls back within the same pending visit", () => {
  const lab = createRoom();
  lab.act("host", "enter", 0);
  lab.read("host", 3000);
  lab.act("host", "leave", 3001);
  lab.act("host", "fail-wake", 3002);
  lab.act("host", "enter", 3100);
  expect(lab.read("host", 3400)).toMatchObject({ attempts: 2, client: "evicted", stage: "entering" });
  expect(lab.read("host", 5550)).toMatchObject({ attempts: 2, stage: "inside" });
});

test("management distinguishes OP, current connection, allowlist and ban", () => {
  const lab = createRoom();
  lab.act("host", "enter", 0);
  lab.invite(3000);
  lab.act("guest", "enter", 3001, true);
  lab.read("guest", 6000, true);
  expect(lab.moderate("guest", "op")).toBe(false);
  expect(lab.moderate("host", "op")).toBe(true);
  expect(lab.moderate("host", "kick")).toBe(true);
  expect(lab.read("guest", 6001)).toMatchObject({ admitted: true, stage: "outside" });
  expect(lab.moderate("host", "ban")).toBe(true);
  expect(lab.read("guest", 6002)).toMatchObject({ known: true, admitted: false, markers: [] });
  expect(lab.invite(6003)).toBe(false);
  expect(lab.read("host", 6004).access).toMatchObject({ operator: true, allowed: true, banned: true });
});
