import { ask, message } from "@tauri-apps/plugin-dialog";
import { check } from "@tauri-apps/plugin-updater";
import { isTauriRuntime } from "./api";

/** Looks for a newer release on GitHub and installs it if the user agrees. */
export async function offerUpdate(): Promise<void> {
  if (!isTauriRuntime() || import.meta.env.DEV) return;
  // No release yet or no network: start the app as usual.
  const update = await check().catch((error) => {
    console.warn("Không kiểm tra được cập nhật:", error);
    return null;
  });
  if (!update) return;
  const agreed = await ask(
    `Đã có QSheet ${update.version} (bạn đang dùng ${update.currentVersion}). App sẽ đóng lại để cài. Cập nhật ngay?`,
    { title: "Có bản mới", kind: "info" }
  );
  if (!agreed) return;
  // On Windows the installer closes the app and starts the new one.
  await update.downloadAndInstall().catch((error) =>
    message(`Cập nhật không thành công: ${error}`, { title: "Cập nhật", kind: "error" })
  );
}
