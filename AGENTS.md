# GraceRead Frontend Agent Instructions

## Mission

Build the **frontend control panel for GraceRead** inside the existing project.

Work on the frontend only. The frontend must be developed independently of the current Rust/Tauri backend, using mock data and mock behaviour where necessary. We will connect it to the existing backend in a later stage.

The goal is to create a clean, usable application interface — not to redesign or replace the backend.

## First: inspect the existing project

Before editing anything:

1. Inspect the project structure and identify the existing frontend entry points, build setup, stylesheets, assets, and dependencies.
2. Read `package.json`, the Vite configuration, TypeScript configuration, and the existing Tauri configuration.
3. Identify the existing minion/character asset. The project has previously used `public/base.gif`; check whether it is still present and use it if available.
4. Identify any existing frontend functionality that must be preserved.
5. Report briefly what you found and what files you intend to change.

Do not assume that old code snippets or previous versions of `App.tsx` are current. The checked-out project is the source of truth.

## Non-negotiable design direction

The interface must be **minimal, restrained, compact, and functional**.

The previous colourful, rounded, heavily padded dashboard style is explicitly unwanted.

### Visual rules

- Use a restrained monochrome palette: near-black, charcoal, white, and neutral greys.
- Use colour only when it communicates something meaningful, such as an active state or warning. Do not add decorative accent colours.
- **No rounded-card dashboard aesthetic.**
- Prefer square corners and sharp edges. Use `border-radius: 0` by default. Do not use pill-shaped controls.
- Avoid large, inflated padding. Keep spacing compact and purposeful.
- Avoid oversized headings, oversized buttons, gradients, glow effects, shadows, glassmorphism, decorative blobs, and visual clutter.
- Use thin borders and subtle contrast to separate sections.
- Use a consistent, restrained type scale. Prioritise readability over visual drama.
- Keep the layout dense enough to make good use of desktop screen space, without making it cramped.
- Do not add decorative icons or emoji everywhere. Use icons only when they improve clarity.
- Do not make every section a separate card. Use the page layout, whitespace, dividers, and alignment to establish hierarchy.
- The result should feel like a focused desktop reading/work application, not a colourful SaaS admin template.

If a design decision is uncertain, choose the simpler and less decorative option.

## Product structure

Create a persistent application shell with a left-hand navigation sidebar and a main content area.

Navigation items:

1. Home
2. Library
3. Reader
4. Conversations
5. Customise Minion
6. Settings

Navigation should work locally in the frontend. Do not introduce a routing dependency if simple state-based navigation is sufficient for the current scope. If the project already has a router, use the existing one.

### 1. Home

The Home page is the main landing page.

Include:

- A compact greeting/header area.
- The GraceRead minion/character, using the existing asset if it is available.
- A simple chat area for interacting with the minion.
- A message input and send action.
- A small “Continue Reading” section with mock book/document entries.
- A compact recent activity section.
- A few useful quick actions, only if they fit naturally.

The chat must work as a **frontend demonstration** using mock responses. Clearly keep this mock behaviour separate from the eventual backend integration. Do not pretend that an actual AI model is connected.

Do not let the minion illustration dominate the entire page. It should be present but proportionate.

### 2. Library

Create a basic library page using mock data.

Show a small set of example books/documents with:

- Title
- Author or file type, where relevant
- Reading progress, where relevant
- A clear action to open the item

Do not implement real file importing or persistence yet unless the existing frontend already has a working implementation that can be preserved.

### 3. Reader

Create the reader page layout as a placeholder for the later reading experience.

It should establish the basic reading workspace and show a mock document/text area. Do not implement a full PDF/EPUB engine or modify existing backend/document-processing code.

### 4. Conversations

Create a basic conversation-history page with mock conversation entries. Include sensible empty states if appropriate.

### 5. Customise Minion

Create a settings-style page for future minion customisation. Use simple, understandable controls and group them logically.

Include mock controls for:

- Personality/tone
- Response style
- Humour level
- Proactiveness
- Reading behaviour, such as explaining difficult passages, giving examples, asking questions, and summarising
- Spoiler boundary

These controls only need to update local frontend state for now. Do not save them to the backend or claim they persist after restarting the app.

### 6. Settings

Create a basic settings page with sections for:

- AI provider and model
- API keys
- Speech/voice
- Appearance
- Privacy and application preferences

These are UI placeholders for now. Do not implement provider connections, API-key storage, or backend settings in this task. Do not expose or hard-code real credentials.

## Frontend/backend separation

This is a critical architectural requirement.

- Keep UI components and pages separate from service/integration code.
- Put mock data in a clearly named mock-data file or folder.
- Put AI interaction behind a small frontend service interface, for example `src/services/ai.ts`.
- The Home page should call that service rather than embedding mock response logic directly inside the page component.
- For this stage, the service should return a clearly identified mock response.
- Keep the service interface simple enough that it can later be replaced with calls to the existing Tauri/Rust commands.
- Do not invent backend command names.
- Do not add fake calls to `invoke()` or create placeholder Rust commands.
- Do not modify Rust files, Tauri commands, database code, provider integrations, or existing backend logic.
- Do not integrate Sarvam/Saaras, Ollama, or any other AI provider in this task.
- Do not remove, rewrite, or replace existing backend work.

The frontend must remain runnable in the existing project.

## Implementation constraints

- Work with the project's existing React, TypeScript, Vite, and Tauri setup.
- Inspect installed dependencies before using them.
- Do not add a UI component library or styling framework just to build this interface.
- Avoid adding dependencies unless there is a clear technical need. Explain any dependency you believe is necessary before adding it.
- Use TypeScript types for shared data structures.
- Keep components reasonably small and responsibilities clear.
- Avoid giant single-file components.
- Avoid unnecessary abstraction, complex state management, and premature architecture.
- Make the interface responsive enough for normal desktop window sizes.
- Do not change Tauri window configuration or permissions unless absolutely necessary for the frontend to run. If a change appears necessary, explain it first.
- Preserve existing assets and unrelated functionality.

## Suggested frontend organisation

Adapt this to the actual project rather than forcing the structure if the repository already has a sensible convention.

```text
src/
  components/
    Sidebar.tsx
    TopBar.tsx
    Minion.tsx
    ChatPanel.tsx
  pages/
    Home.tsx
    Library.tsx
    Reader.tsx
    Conversations.tsx
    Customise.tsx
    Settings.tsx
  services/
    ai.ts
  data/
    mockData.ts
  types/
    index.ts
  App.tsx
  App.css
```

Do not create empty files or folders just to match this tree.

## Working process

1. Inspect the repository and report the current structure.
2. Identify the smallest set of files needed for the frontend shell.
3. Implement the navigation shell and Home page first.
4. Run the project's existing type-check/build commands.
5. Fix errors introduced by your changes.
6. Implement the remaining pages.
7. Run the checks again.
8. Review the interface against the design rules above. Remove unnecessary colour, rounding, padding, cards, shadows, and decoration.
9. Summarise the files changed, what works, what remains mocked, and the exact command used to verify the frontend.

Do not make unrelated refactors. Do not silently overwrite or delete existing work. If a file needs substantial replacement, inspect it first and preserve any unrelated functionality.

## Acceptance criteria

The task is complete only when:

- The application starts using the existing project setup.
- The six navigation destinations are present and usable.
- Home includes the minion, a working mock chat interaction, Continue Reading, and recent activity.
- Library, Reader, Conversations, Customise Minion, and Settings each have a usable initial layout.
- Mock data and mock AI behaviour are clearly separated from UI components.
- No actual backend/provider integration has been added.
- No Rust/backend files have been modified.
- Existing assets and unrelated functionality have been preserved.
- TypeScript and the production build pass, or any pre-existing failures are clearly identified.
- The design is minimal, mostly monochrome, compact, square-cornered, and free of decorative dashboard styling.

## Final report

When finished, provide:

1. A short summary of the implemented frontend.
2. The list of files created or changed.
3. The build/type-check commands run and their results.
4. Any known limitations or unresolved issues.
5. A clear statement confirming that the existing backend was left untouched and the frontend is ready for a later integration stage.

Do not start backend integration as part of this task.
