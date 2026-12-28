import { ConfirmDialog } from "./ui";

/**
 * Asks before a run is cancelled, because its agents stop at once and the run
 * can only be started over. The run page and the runs list share it so both
 * ask in the same words.
 */
export function CancelRunDialog({
  open,
  runTitle,
  pending,
  onConfirm,
  onClose,
}: {
  open: boolean;
  runTitle: string;
  pending: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <ConfirmDialog
      open={open}
      title="Cancel this run?"
      description={
        <>
          <span className="font-medium text-fg-2">{runTitle}</span> stops where it is. You can retry
          it later, but it won't continue from this point.
        </>
      }
      confirmLabel="Cancel run"
      pendingLabel="Cancelling…"
      cancelLabel="Keep running"
      pending={pending}
      onConfirm={onConfirm}
      onCancel={onClose}
    />
  );
}
