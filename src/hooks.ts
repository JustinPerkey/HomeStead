import { useCallback } from "react";

import { errorMessage } from "./api";

export type ErrorSink = (message: string | null) => void;

/** Wraps a command call so every panel reports failures the same way: run the
 *  work, clear the banner on success, show the message on failure.
 *
 *  Returns whether the call succeeded, so callers can skip follow-up work
 *  (closing a form, clearing an input) when it didn't. */
export function useGuard(onError: ErrorSink) {
  return useCallback(
    async (work: () => Promise<unknown>): Promise<boolean> => {
      try {
        await work();
        onError(null);
        return true;
      } catch (err) {
        onError(errorMessage(err));
        return false;
      }
    },
    [onError],
  );
}
