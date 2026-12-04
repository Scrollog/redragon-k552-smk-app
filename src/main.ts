import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { pickBackend } from "./lib/backend";

const backend = await pickBackend();
mount(App, { target: document.getElementById("app")!, props: { backend } });
