import { mount } from "svelte";
import "@fontsource-variable/google-sans-flex";
import "@fontsource-variable/noto-sans-jp";
import ReturnVisit from "./ReturnVisit.svelte";

const element = document.querySelector("#return-app");
if (element) mount(ReturnVisit, { target: element });
