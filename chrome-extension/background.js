const HOST = "com.omni.explorer";
const isNewer = (remote, local) => {
  const a = remote.split(".").map(Number), b = local.split(".").map(Number);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  }
  return false;
};
chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  chrome.runtime.sendNativeMessage(HOST, message, response => {
    if (chrome.runtime.lastError) sendResponse({ok:false, error:chrome.runtime.lastError.message});
    else {
      response ||= {ok:false};
      if (message.type === "status" && response.extension_version && isNewer(response.extension_version, chrome.runtime.getManifest().version)) {
        chrome.runtime.reload();
      }
      sendResponse(response);
    }
  });
  return true;
});
