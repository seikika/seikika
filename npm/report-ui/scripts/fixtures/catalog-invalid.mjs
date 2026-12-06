// Test declarations only. Nothing here is included in a standard or example build.
const field = (field, id = "test/" + field.toLowerCase()) => ({
  apiVersion: 1, target: "field", id, kind: "Repository", field,
  mount(element) { element.textContent = "unexpected mount"; },
});
export default [
  { get id() { throw new Error("Invalid registration metadata"); } },
  null, { ...field("observedAt"), apiVersion: 99 },
  field("releasedAt"), field("releasedAt", "test/conflict"),
  field("nextReviewAt", "test/repeated"), field("unused", "test/repeated"),
  { ...field("tier"), async mount() { throw new Error("Async mount"); } },
  field("secret"), field("nullable"), field("list"),
  {
    ...field("title"), mount(element, _props, signal) {
      (window.extensionAborts ??= []);
      signal.addEventListener("abort", () => window.extensionAborts.push("field"), { once: true });
      element.textContent = "partial write";
      throw new Error("Test partial mount");
    },
  },
  {
    apiVersion: 1, target: "layout", id: "test/bad-layout", kind: "Repository",
    mount(element, _props, signal) {
      (window.extensionAborts ??= []);
      signal.addEventListener("abort", () => window.extensionAborts.push("layout"), { once: true });
      element.append(Object.assign(document.createElement("slot"), { name: "facts" }));
    },
  },
  {
    apiVersion: 1, target: "layout", id: "test/changing-layout", kind: "Group",
    mount(element) {
      for (const name of ["context", "scores", "facts", "actions"]) {
        element.append(Object.assign(document.createElement("slot"), { name }));
      }
      const toggle = document.createElement("button");
      toggle.textContent = "Remove facts region";
      toggle.onclick = () => element.querySelector("slot[name=facts]").remove();
      element.append(toggle);
    },
  },
  // Version 2: a page missing slots, a block whose mount throws after writing, and a block whose
  // required field the entity lacks. The test places both blocks on the GitHubApp page.
  {
    apiVersion: 2, target: "page", id: "test/short-page", kind: "GitHubApp",
    mount(element) { element.append(Object.assign(document.createElement("slot"), { name: "what" })); },
  },
  {
    apiVersion: 2, target: "block", id: "test/throwing-block",
    mount(element) { element.textContent = "partial block"; throw new Error("Test block mount"); },
  },
  {
    apiVersion: 2, target: "block", id: "test/needs-missing", requires: ["fields.nothing"],
    mount(element) { element.textContent = "unexpected mount"; },
  },
];
