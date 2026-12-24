interface ToastBannerProps {
  message: string | null;
}

export function ToastBanner({ message }: ToastBannerProps) {
  if (!message) return null;
  return (
    <div className="toast-banner" role="status" aria-live="polite">
      {message}
    </div>
  );
}
