<script lang="ts">
  let {size=20}:{size?:number}=$props();
</script>
<svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
  <g><circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="3" stroke-linecap="round" pathLength="360" stroke-dasharray="240 120"/></g>
</svg>
<style>
  svg{flex:none;display:block}
  @media(prefers-reduced-motion:no-preference){
    svg{animation:turn 3600ms linear infinite}
    g{transform-origin:center;animation:accent 3600ms infinite}
    circle{animation:reach 1200ms cubic-bezier(.4,0,.2,1) infinite}
  }
  /* Two constant revolutions plus one accented revolution every three beats. */
  @keyframes turn{from{transform:rotate(-90deg)}to{transform:rotate(630deg)}}
  @keyframes accent{
    0%,66.666%{transform:rotate(0deg);animation-timing-function:cubic-bezier(.4,0,.2,1)}
    98%,100%{transform:rotate(360deg)}
  }
  @keyframes reach{
    0%{stroke-dasharray:36 324;stroke-dashoffset:0}
    50%{stroke-dasharray:312 48;stroke-dashoffset:-42}
    100%{stroke-dasharray:36 324;stroke-dashoffset:-360}
  }
</style>
