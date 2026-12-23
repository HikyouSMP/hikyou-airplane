import { expect, test } from "bun:test";
import { serverRows, worldAction, worldStatus } from "../src/features/multiplayer/worldPresentation.ts";
import { project } from "../src/features/multiplayer/map/mapMarker.ts";

const local = { id: "local", hostedHere: true, address: null };
const remote = { id: "remote", hostedHere: false, address: "example.test:25565" };

test("the visible action reflects host state and external address separately", () => {
  expect(worldAction(local, "stopped")).toBe("open");
  expect(worldAction(local, "running")).toBe("local");
  for (const state of ["preparing", "starting", "stopping", undefined]) {
    expect(worldAction(local, state)).toBeNull();
  }
  expect(worldAction(remote, undefined)).toBe("join");
  expect(worldAction({ ...remote, address: null }, undefined)).toBeNull();
});

test("rows keep their saved order and empty groups do not become destinations", () => {
  const groups = [{ id: "empty", worlds: [] }, { id: "a", worlds: [remote, local] }];
  expect(serverRows(groups).map(({ world }) => world.id)).toEqual(["remote", "local"]);
});

test("local presence is not shown for a stopped server or attributed to a remote server", () => {
  expect(worldStatus(local, "stopped", ["Yuki"], ", ").key).toBe("state_stopped");
  expect(worldStatus(remote, undefined, ["Yuki"], ", ").key).toBe("state_remote");
  expect(worldStatus(local, "running", ["Yuki", "Ren", "Kai", "Taro"], ", ")).toEqual({
    key: "named_players_more", values: { names: "Yuki, Ren, Kai", count: 1 },
  });
});

test("map projects points relative to its fixed center and preserves inside coordinates", () => {
  const map = { width: 64, height: 48, center_x: 100, center_z: -100, step: 4 };
  expect(project(map, { x: 224, z: -100 })).toEqual({ x: 63, z: 24, outside: false,distant:false, angle: 0 });
  expect(project(map, { x: -100, z: -100 })).toEqual({ x: 0, z: 24, outside: true,distant:false, angle: 180 });
  expect(project(map,{x:740,z:-100})?.distant).toBe(true);
  const north = project(map, { x: 100, z: -500 });
  expect(north).toMatchObject({ x: 32, outside: true, angle: -90 });
  expect(north?.z).toBe(0);
  const southeast = project(map, { x: 300, z: 100 });
  expect(southeast).toMatchObject({ outside: true, angle: 45 });
  expect(southeast?.x).toBe(64);
  expect(southeast?.z).toBe(48);
  expect(project(map, { x: Infinity, z: 100 })).toBeNull();
  expect(project(map, { x: 100, z: -100, yaw: 0 })?.heading).toBe(90);
  expect(project(map, { x: 100, z: -100, yaw: 90 })?.heading).toBe(180);
  expect(project({ ...map, step: 0 }, { x: 100, z: -100 })).toBeNull();
});
