import {test,expect} from "bun:test";
import {locatorColor,loginColors} from "../src/features/multiplayer/map/locatorColor.ts";

test("locator folds UUID words and normalizes brightness",()=>{
  expect(locatorColor("00000000-0000-0000-0000-000000ff8000")).toEqual([230,115,0]);
  expect(locatorColor("00ff00000000000000ff0000000000ff")).toEqual([0,0,230]);
  expect(locatorColor("00000000000000000000000000000000")).toEqual([230,230,230]);
  expect(locatorColor("Alex")).toBeNull();
});
test("chat cannot supply a display UUID",()=>{
  const message="UUID of player Alex is 00000000-0000-0000-0000-00000000ff00";
  expect(loginColors(["[12:31:42 INFO]: <Kai> "+message]).alex).toBeUndefined();
  expect(loginColors(["[12:31:42 INFO]: "+message]).alex).toEqual([0,230,0]);
});
