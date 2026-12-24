// Several networks in a project: switching between them keeps each one's edits.
import { beforeEach, describe, expect, it } from "vitest";
import { newProject } from "../src/project";
import {
  applied,
  networkSelected,
  networkTextsNow,
  newProjectStarted,
  projectOpened,
  projectSaved,
  projectUnsaved,
  setDescription,
  unsavedNetworks,
  useProject,
  useSession,
  writableProject,
} from "../src/store";

const project = { ...newProject("p"), inputs: [], selectedInputs: null, network: "a.boo", networks: ["a.boo", "b.boo", "gone.boo"], selectedNetwork: "a.boo" };
const text = () => useSession.getState().description;
const unsaved = () => unsavedNetworks(useProject.getState(), text());

describe("a project's networks", () => {
  beforeEach(() => {
    newProjectStarted();
    projectOpened({
      folder: "/p",
      project,
      description: "A",
      networkTexts: { "a.boo": "A", "b.boo": "B" },
      networkErrors: { "gone.boo": "it isn't in /p" },
      inputFiles: {},
      saved: true,
    });
    setDescription({ name: "p", description: "A" });
  });

  it("keep their edits when another is used", () => {
    setDescription({ description: "A edited" });
    networkSelected("b.boo");
    expect(text()).toBe("B");
    setDescription({ description: "B edited" });
    networkSelected("a.boo");
    expect(text()).toBe("A edited");
    expect(networkTextsNow(useProject.getState(), text())).toEqual({ "a.boo": "A edited", "b.boo": "B edited" });
    expect(unsaved()).toEqual(["a.boo", "b.boo"]);
    projectSaved({ folder: "/p", description: text() });
    expect(unsaved()).toEqual([]);
  });

  it("can be switched without changing the project, and need applying", () => {
    applied({ id: 3, description: "A" });
    networkSelected("b.boo");
    expect(useProject.getState().project.network).toBe("b.boo");
    expect(useSession.getState()).toMatchObject({ id: 3, applied: null });
    expect(unsaved()).toEqual([]);
    expect(projectUnsaved(useProject.getState())).toBe(false);
    expect(writableProject(useProject.getState()).network).toBe("a.boo");
  });

  it("that couldn't be read can't be used", () => {
    expect(() => networkSelected("gone.boo")).toThrow(/gone.boo/);
    expect(text()).toBe("A");
  });

  it("aren't unsaved when the selected one is missing and another was opened", () => {
    projectOpened({ folder: "/p", project: { ...project, network: "b.boo" }, description: "B", networkTexts: { "b.boo": "B" }, inputFiles: {}, saved: true });
    expect(projectUnsaved(useProject.getState())).toBe(false);
  });
});
