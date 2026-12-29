// @spikes/client: talk to the spikes engine over WebSocket (or, in the desktop app, Tauri IPC).

export * from "./client";
export * from "./frame";
export * from "./input";
// (These instead of the messages' own types of the same names.)
export { listedPlaces, locate, networkOf, populationsOf, unlocated } from "./network";
export type { ListedNeuron, ListOf, Network, NetworkPreview, Neuron, NeuronList, NeuronSet } from "./network";
export type * from "./generated/index";
