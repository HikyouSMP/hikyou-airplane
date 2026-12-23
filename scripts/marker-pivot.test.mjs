import {test,expect} from "bun:test";
import {markerOffset} from "../src/features/multiplayer/map/markerPivot.ts";

test("transparent padding shifts the pivot without scaling the sprite",()=>{
  const pixels=new Uint8ClampedArray(8*8*4);
  expect(markerOffset(pixels,8)).toEqual({x:0,y:0});
  for(let y=1;y<=4;y++)for(let x=3;x<=6;x++)pixels[(8*y+x)*4+3]=255;
  expect(markerOffset(pixels,8)).toEqual({x:-3/8,y:3/8});
  pixels.fill(255);
  expect(markerOffset(pixels,8)).toEqual({x:0,y:0});
});
