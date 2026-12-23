// How long an object may take to be collected before a test counts it as leaked. It must stay
// well under the 60 seconds that `/common/slow.py?delay=60000` takes to answer, or a document
// held until its request ends would pass.
const COLLECTION_LIMIT_MS = 10000;

// Collect garbage until the target of `weakRef` is gone. Return false if it is still there
// after `COLLECTION_LIMIT_MS`.
//
// One collection is not enough to wait for: a removed `<iframe>` is let go only after a message
// to the constellation and back, which can take longer than any fixed wait on a busy machine.
async function isCollected(weakRef) {
  const deadline = performance.now() + COLLECTION_LIMIT_MS;
  do {
    await TestUtils.gc();
    await TestUtils.gc();
    if (weakRef.deref() === undefined) {
      return true;
    }
    // `deref` keeps the target alive until the end of the job, so leave the job.
    await new Promise(resolve => step_timeout(resolve, 100));
  } while (performance.now() < deadline);
  return false;
}

// Create an `<iframe>` element with the given script contents and then
// return true if `<iframe>`'s document is no longer resident in memory.
async function createAndDestroyIframeWithHTML(html, message, ms_delay = 100) {
  const waitForFrameMessage = new Promise((resolve) => {
    window.addEventListener("message", (event) => {
      if (event.data == (message || "testStarted")) {
        resolve();
      }
    })
  });

  const iframe = document.createElement("iframe");
  iframe.srcdoc = `<html><script>window.parent.postMessage("testStarted");</script>${html}<\/html>`;
  document.body.appendChild(iframe);

  // Wait for the document to signal that it has parsed and started the test.
  await waitForFrameMessage;
  // A small timeout to ensure that things move forward enough.
  await new Promise(resolve => step_timeout(resolve, ms_delay));

  const weakDocument = new WeakRef(iframe.contentDocument);
  iframe.remove();

  return isCollected(weakDocument);
}
