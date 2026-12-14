import { useCallback, useEffect, useRef, useState } from "react";
import type { Update } from "@tauri-apps/plugin-updater";
import {
  checkForUpdate,
  getAppVersion,
  installUpdate,
  type UpdateUiState,
} from "../update";

export function useAppUpdater(isNative: boolean) {
  const [appVersion, setAppVersion] = useState("0.1.0");
  const [updateState, setUpdateState] = useState<UpdateUiState>({
    phase: "idle",
  });
  const pendingUpdateRef = useRef<Update | null>(null);

  // Load app version & silently scan for OTA updates on startup
  useEffect(() => {
    let cancelled = false;
    getAppVersion().then((v) => {
      if (!cancelled) setAppVersion(v);
    });

    if (isNative) {
      checkForUpdate().then((result) => {
        if (cancelled) {
          if (result.status === "available") {
            result.update.close().catch(() => {});
          }
          return;
        }
        if (result.status === "available") {
          pendingUpdateRef.current = result.update;
          setUpdateState({
            phase: "available",
            version: result.update.version,
            date: result.update.date,
            body: result.update.body,
          });
        }
      });
    }

    return () => {
      cancelled = true;
      pendingUpdateRef.current?.close().catch(() => {});
      pendingUpdateRef.current = null;
    };
  }, [isNative]);

  const checkUpdate = useCallback(async () => {
    if (
      updateState.phase === "checking" ||
      updateState.phase === "downloading" ||
      updateState.phase === "installing"
    ) {
      return;
    }

    if (pendingUpdateRef.current) {
      await pendingUpdateRef.current.close().catch(() => {});
      pendingUpdateRef.current = null;
    }

    setUpdateState({ phase: "checking" });
    const result = await checkForUpdate();

    if (result.status === "unsupported") {
      setUpdateState({ phase: "unsupported", message: result.message });
    } else if (result.status === "up-to-date") {
      setUpdateState({ phase: "up-to-date" });
    } else if (result.status === "available") {
      pendingUpdateRef.current = result.update;
      setUpdateState({
        phase: "available",
        version: result.update.version,
        date: result.update.date,
        body: result.update.body,
      });
    } else {
      setUpdateState({ phase: "error", message: result.message });
    }
  }, [updateState.phase]);

  const runInstallUpdate = useCallback(async () => {
    const update = pendingUpdateRef.current;
    if (!update) return;
    const version = update.version;
    setUpdateState({
      phase: "downloading",
      version,
      progress: { downloaded: 0, finished: false },
    });

    try {
      await installUpdate(update, (progress) => {
        if (progress.finished) {
          setUpdateState({ phase: "installing", version });
        } else {
          setUpdateState({ phase: "downloading", version, progress });
        }
      });
      pendingUpdateRef.current = null;
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setUpdateState({
        phase: "error",
        message:
          msg.replace(/^Error:\s*/i, "").trim() || "Cập nhật không thành công.",
      });
    }
  }, []);

  const updateAvailableVersion =
    updateState.phase === "available" ||
    updateState.phase === "downloading" ||
    updateState.phase === "installing"
      ? updateState.version
      : null;

  const updateBusy =
    updateState.phase === "downloading" || updateState.phase === "installing";

  return {
    appVersion,
    updateState,
    updateAvailableVersion,
    updateBusy,
    checkUpdate,
    installUpdate: runInstallUpdate,
  };
}
