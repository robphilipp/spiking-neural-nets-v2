// The help pages about topics and git, bundled from docs/topics-and-git/ at the repository root.

import topics from "../../../docs/topics-and-git/README.md?raw";
import git from "../../../docs/topics-and-git/git.md?raw";

/** In reading order, by file name (how the pages link to each other). */
export const topicsHelpPages: Array<{ path: string; source: string }> = [
  { path: "README.md", source: topics },
  { path: "git.md", source: git },
];
