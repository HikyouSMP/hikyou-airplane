<script lang="ts">
  let edge:HTMLDivElement;
  let {strip}:{strip?:HTMLDivElement}=$props();
  $effect(()=>{
    const target=strip;
    if(!target)return;
    target.addEventListener("transitionrun",follow);
    return ()=>target.removeEventListener("transitionrun",follow);
  });
  function follow(event:TransitionEvent){
    if(event.target!==event.currentTarget || event.propertyName!=="transform" ||
       !(event.target instanceof HTMLElement) || matchMedia("(prefers-reduced-motion: reduce)").matches)return;
    const slide=event.target.getAnimations().find(a=>a instanceof CSSTransition && a.transitionProperty==="transform");
    const duration=Number(slide?.effect?.getTiming().duration);
    const opacity=getComputedStyle(edge).opacity;
    edge.getAnimations().forEach(a=>a.cancel());
    if(!slide||!duration)return;
    const fade=edge.animate([{opacity},{opacity:1,offset:.18},{opacity:1,offset:.64},{opacity:0}],{duration,easing:"ease-in-out"});
    fade.currentTime=slide.currentTime;
  }
</script>
<div class="slide-edges" bind:this={edge} aria-hidden="true"></div>
<style>
  .slide-edges {
    position:absolute;
    inset:0;
    opacity:0;
    pointer-events:none;
    mask-image:linear-gradient(to right, black, transparent 28px, transparent calc(100% - 28px), black);
    background:linear-gradient(to right, var(--ink-2), transparent 24px, transparent calc(100% - 24px), var(--ink-2));
    backdrop-filter:blur(3px);
  }
  @media(prefers-reduced-motion:reduce){.slide-edges{display:none}}
</style>
