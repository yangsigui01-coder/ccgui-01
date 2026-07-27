import type { AutoSessionMetadata } from "../../types";

type StartThreadForWorkspace = (
  workspaceId: string,
  options: {
    engine: "codex";
    activate: boolean;
    autoSession: AutoSessionMetadata;
  },
) => Promise<string | null>;

type FreshTeamThreadOptions = {
  workspaceId: string;
  sessionPurpose: string;
  visibility: "hidden" | "user-visible";
  activate: boolean;
  failureMessage: string;
};

export async function startFreshTeamThread(
  startThreadForWorkspace: StartThreadForWorkspace,
  options: FreshTeamThreadOptions,
): Promise<string> {
  const threadId = await startThreadForWorkspace(options.workspaceId, {
    engine: "codex",
    activate: options.activate,
    autoSession: {
      sessionPurpose: options.sessionPurpose,
      visibility: options.visibility,
      ownerFeature: "team-control-plane",
      createdBy: "user",
      autoArchive: false,
    },
  });
  if (!threadId) {
    throw new Error(options.failureMessage);
  }
  return threadId;
}
