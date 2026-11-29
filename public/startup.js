// This runs independently of the React bundle so a slow or failed bundle can still be retried.
{
  const startup = document.getElementById("startup");
  const statusText = document.getElementById("startup-status");
  const retry = document.getElementById("startup-retry");
  const english = !navigator.language.toLowerCase().startsWith("zh");
  startup.lang = english ? "en" : "zh-CN";
  if (english) {
    statusText.textContent = "Starting dlazy…";
    retry.textContent = "Reload and retry";
  }

  const timer = setTimeout(() => {
    statusText.textContent = english ? "Starting dlazy is taking longer than expected." : "启动耗时较长，可以刷新重试。";
    retry.hidden = false;
  }, 8000);

  retry.addEventListener("click", () => window.location.reload());
  window.addEventListener("dlazy:ready", () => {
    clearTimeout(timer);
    startup.hidden = true;
  }, { once: true });
}
