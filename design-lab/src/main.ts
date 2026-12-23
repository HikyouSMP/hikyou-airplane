import { mount } from "svelte";
import "@fontsource-variable/google-sans-flex";
import "@fontsource-variable/noto-sans-jp";
import Lab from "./Lab.svelte";

const target = document.getElementById("lab");
if (target) mount(Lab, { target });
