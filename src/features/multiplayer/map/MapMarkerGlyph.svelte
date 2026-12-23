<script lang="ts">
  import { spriteOffset } from "./markerPivot";
  import { Spring } from "svelte/motion";
  import type { project } from "./mapMarker";

  type Position = NonNullable<ReturnType<typeof project>>;
  let { name, position, texture,color,activityTexture }: { activityTexture?:string|null;name: string; position: Position; texture?:string|null;color?:number[] } = $props();
  const tint=$props.id();
  let failed = $state<string|null>(null);
  const location = new Spring({ x: 0, z: 0 },{stiffness:.045,damping:.39,precision:.01});
  let previous: Position | undefined;
  const bearing = new Spring(0, { stiffness: .09, damping: .52, precision: .05 });
  let target = 0;
  let offset=$state({x:0,y:0});
  $effect(()=>{
    let active=true;
    offset={x:0,y:0};
    if(texture?.startsWith("data:image/png;base64,")){
      void spriteOffset(texture).then(point=>{if(active)offset=point});
    }
    return ()=>{active=false};
  });

  $effect(() => {
    const next = position;
    const heading = next.heading ?? (next.outside ? next.angle : -90);
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const delta = heading - target;
    if (!previous || delta % 360 !== 0) {
      target = previous ? target + delta - 360 * Math.round(delta / 360) : heading;
      void bearing.set(target, { instant: !previous || reduced });
    }
    if (previous?.x !== next.x || previous.z !== next.z) {
      const smallMove = previous && Math.hypot(previous.x - next.x, previous.z - next.z) <= 16;
      const animate = smallMove && !reduced;
      void location.set({ x: next.x, z: next.z }, { instant: !animate });
    }
    previous = next;
  });
</script>

{#if color}
  <defs><filter id={tint} color-interpolation-filters="sRGB">
    <feColorMatrix values={`${color[0]/255} 0 0 0 0  0 ${color[1]/255} 0 0 0  0 0 ${color[2]/255} 0 0  0 0 0 1 0`}/>
  </filter></defs>
{/if}
<g transform={`translate(${location.current.x} ${location.current.z})`} class={{ "edge": position.outside }} fill={color?`rgb(${color.join(",")})`:undefined} data-player={name} aria-label={name} role="img">
  <rect x="-2" y="-2" width="4" height="4" fill="transparent" stroke="none"/>
  {#if texture?.startsWith("data:image/png;base64,") && failed !== texture}
    <image href={texture} x={offset.x-1.5} y={offset.y-1.5} width="3" height="3" preserveAspectRatio="xMidYMid meet" style="image-rendering:pixelated"
      transform={`rotate(${bearing.current+90})`}
      filter={color?`url(#${tint})`:undefined} onerror={()=>failed=texture ?? null}/>
  {:else if position.outside || position.heading !== undefined}
    <path d="M1.7 0 -1.2 -1.2 -0.6 0 -1.2 1.2Z" transform={`rotate(${bearing.current})`} />
  {:else}
    <circle r="1.05" />
  {/if}
  {#if activityTexture?.startsWith("data:image/png;base64,")}
    <g transform={`translate(${Math.min(61,Math.max(3,location.current.x))-location.current.x} ${Math.min(45,Math.max(3,location.current.z<7?location.current.z+4:location.current.z-4))-location.current.z})`} stroke="none">
      <image href={activityTexture} x="-1.6" y="-1.6" width="3.2" height="3.2" style="image-rendering:pixelated;filter:drop-shadow(0 .15px .14px #0009)"/>
    </g>
  {/if}
</g>
