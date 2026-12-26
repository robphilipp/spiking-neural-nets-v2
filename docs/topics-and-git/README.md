# Topics

A topic is a folder of related projects, with a description and notes of its own: the projects that ask one question, say,
or that build on each other. A topic can also keep versions of its files, with [git](git.md).

A [project](projects.md) is one experiment: one or more networks, the input files that drive them, and how to run them and show the
result. Every network in a project has to work with every input file in it. Projects that need different inputs are
separate projects, and the topic is what keeps them together.

Topics need the desktop app, since a web page can't open folders.

Pages:

1. [Topics](README.md): making them, and what's in one
2. [Projects](projects.md): what's in one, and which networks and input files go together
3. [Versions with git](git.md): commits, history, branches, and sharing

## Making a topic

All of these are on the Topics page:

- **New topic…** makes a folder with the topic's name, where you choose. If that folder is there already, it becomes the
  topic.
- **Open topic…** opens a folder that is a topic. If it isn't one yet, the app offers to make it one: that adds a `topic.toml`
  and a notes page, and the projects in the folder become the topic's. Their files stay as they are.
- **Clone…** copies a topic from a git repository, such as one on GitHub: see [cloning](git.md#cloning-a-topic).

The list on the left has the topics you've opened on this computer. The × beside one takes it off the list; its files stay.

## Projects in a topic

A topic's projects are the folders directly inside it that have a `project.toml` or a `.boo` file. What's in them is on
[a page of its own](projects.md).

- **New project…** starts one with an empty network, opened in the editor.
- **Copy a project here…** copies a project's folder into the topic. The original stays where it is, and the two don't affect
  each other afterwards.

Choosing a project asks whether to run it or edit its network, and opens it then. The open one is marked, with a **Close**
button. Closing it, or opening another, asks first if it has unsaved edits.

The folder button at the end of a project's row removes it from the topic. As the project is a folder in the topic's, its files
have to go somewhere:

- **Move to…** moves its folder to a place you choose. It's then listed under *Other projects*.
- **Move to Trash** does what it says. You can get it back from there. (On a Mac; elsewhere, move it to another folder.)

If other projects in the topic use its files, such as its data, the app says which: they won't find them any more. A project that `topic.toml` lists
but that isn't there has an × instead, which takes it off the list.

A project belongs to one topic, because it lives in that topic's folder. A project outside any topic opens and runs as usual.

## Description and notes

The pencil changes the topic's name and description. **Description** shows all of the description, and **Notes** opens the
topic's notes page: a Markdown file that you write in any text editor, which can link to other pages beside it.

## The topic file

`topic.toml` is what makes a folder a topic. The app writes it, and you can edit it too:

```toml
# @doc[start]
# # Rings
#
# What happens to waves of spikes going round a ring of neurons?
# @doc[end]

name = "Rings"
docs = "docs/notes.md"
projects = ["ring", "ring-even-spaced", "ring-jitter"]
```

- The comment between `@doc[start]` and `@doc[end]` is the description, in Markdown.
- `docs` is the notes page that **Notes** opens.
- `projects` sets the order in the list. A project that isn't in it comes after those that are.
