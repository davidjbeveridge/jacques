import { render } from "solid-js/web";
import { App } from "./App";

const container = document.getElementById("root");

if (!container) {
  throw new Error("Presentation Studio could not find its root element.");
}

render(() => <App />, container);
