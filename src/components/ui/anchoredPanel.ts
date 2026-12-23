// Popovers live in the top layer, outside the dialog's scrolling clip.
export function anchoredPanel(panel: HTMLElement, anchor: () => HTMLElement | undefined) {
  function place() {
    const trigger = anchor();
    if (!trigger) return;
    const rect=trigger.getBoundingClientRect();
    const bounds=trigger.closest("dialog")?.getBoundingClientRect();
    const gap = 8;
    if(panel.getAttribute("role")==="menu"){
      panel.style.minWidth=Math.min(innerWidth-2*gap,Math.max(180,rect.width))+"px";
    }
    const below = Math.min(innerHeight,bounds?.bottom??innerHeight) - rect.bottom - (bounds?3:2)*gap;
    panel.style.boxSizing="border-box";
    const above = rect.top - Math.max(0,bounds?.top??0) - 2 * gap;
    const down=panel.dataset.below==="true" && below>=88;
    panel.style.maxHeight = (down?below:Math.max(above, below, 44)) + "px";
    const up = !down && panel.offsetHeight > below && above > below;
    panel.style.top = (up ? rect.top - gap - panel.offsetHeight : rect.bottom + gap) + "px";
    panel.style.left = Math.max(gap, Math.min(rect.left, innerWidth - panel.offsetWidth - gap)) + "px";
  }
  function dismiss(event: Event) {
    if (event.type === "scroll") {
      const trigger = anchor();
      if (!trigger || !(event.target instanceof Node) || !event.target.contains(trigger)) return;
    }
    if (panel.matches(":popover-open")) panel.hidePopover();
  }
  function toggle() {
    if (panel.matches(":popover-open")) {
      place();
      panel.style.visibility = "visible";
      window.addEventListener("resize", dismiss);
      window.addEventListener("scroll", dismiss, true);
    } else cleanup();
  }
  function cleanup() {
    window.removeEventListener("resize", dismiss);
    window.removeEventListener("scroll", dismiss, true);
  }
  function hideUntilPlaced(event:Event) {
    panel.style.visibility="hidden";
    if((event as ToggleEvent).newState==="open")queueMicrotask(()=>{
      if(!panel.matches(":popover-open"))return;
      place();
      panel.style.visibility="visible";
    });
  }
  panel.addEventListener("beforetoggle", hideUntilPlaced);
  panel.addEventListener("toggle", toggle);
  return { destroy() { cleanup(); panel.removeEventListener("beforetoggle",hideUntilPlaced); panel.removeEventListener("toggle", toggle); } };
}
