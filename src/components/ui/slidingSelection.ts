import { tick } from "svelte";

// Measure the selected control, not a fixed row index: the rail can become horizontal.
export function slidingSelection(nav: HTMLElement, _active: string) {
  const highlight = nav.querySelector<HTMLElement>(".selection");
  function align() {
    const item = nav.querySelector<HTMLElement>('button[aria-current="page"],button[aria-pressed="true"]');
    if (!highlight || !item || !item.offsetWidth) return;
    highlight.style.width = item.offsetWidth + "px";
    highlight.style.height = item.offsetHeight + "px";
    highlight.style.transform = `translate(${item.offsetLeft}px,${item.offsetTop}px)`;
  }
  const observer = new ResizeObserver(align);
  observer.observe(nav);
  nav.querySelectorAll("button").forEach(button => observer.observe(button));
  return {
    update() { void tick().then(align); },
    destroy() { observer.disconnect(); }
  };
}
