import { test } from "node:test";
import assert from "node:assert/strict";
import { Window } from "happy-dom";
import { api } from "../dist/client/api.js";
import { knowledgeCatalog } from "../dist/client/knowledge-catalog.js";

test("knowledge catalogs preserve library scope, paging filters, retry and fixed versions", async (t) => {
  const window = new Window();
  const saved = new Map(["window", "document", "Node"].map(key => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  Object.assign(globalThis, { window, document: window.document, Node: window.Node });
  t.after(async () => {
    for (const [key, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else delete globalThis[key];
    }
    await window.happyDOM.close();
  });
  const settle = () => new Promise(resolve => setImmediate(resolve));
  for (const base of ["/v1", "/admin/deployment/workspaces/workspace-a"]) {
    let selected = "", fail = false, hold;
    const paths = [], opened = [];
    const asset = { asset_id: "document-a", title: "API <img src=x> 指南", version: 3, knowledge_base_id: "library-a" };
    const mock = t.mock.method(api, "get", async (path, signal) => {
      paths.push(path);
      if (hold) return hold.promise;
      if (fail) { fail = false; throw new Error("暂时不可用"); }
      assert.equal(signal.aborted, false);
      return path.includes("knowledge_base_id=") ? { items: [], next_after: null }
        : path.includes("after=") ? { items: [{ ...asset, asset_id: "document-b", title: "API 第二篇" }], next_after: null }
        : { items: [asset], next_after: "document-a" };
    });
    const catalog = knowledgeCatalog(base, new AbortController().signal, asset => opened.push(asset), {
      selected: () => selected, choices: () => [{ knowledge_base_id: "library-a", name: "研发规范" }],
    });
    document.body.replaceChildren(catalog.root);
    const click = name => {
      const button = [...catalog.root.querySelectorAll("button")].find(item => item.textContent === name);
      assert.ok(button, name); button.click();
    };
    await catalog.reload();
    assert.equal(paths[0], `${base}/assets?kind=knowledge&limit=25`);
    assert.match(catalog.root.textContent, /研发规范.*版本 v3/s);
    assert.equal(catalog.root.querySelector("img"), null);
    click(asset.title);
    assert.equal(opened[0].version, 3);
    const query = catalog.root.querySelector("input");
    query.value = "第二篇";
    query.dispatchEvent(new window.Event("input"));
    assert.equal(catalog.root.querySelectorAll("article").length, 0);
    fail = true;
    click("加载更多文档"); await settle();
    assert.match(catalog.root.textContent, /暂时不可用/);
    click("重试读取"); await settle();
    assert.equal(paths.at(-1), `${base}/assets?kind=knowledge&limit=25&after=document-a`);
    assert.equal(catalog.root.querySelectorAll("article").length, 1);
    assert.match(catalog.root.textContent, /已加载 2 篇 · 当前显示 1 篇/);
    click("清除筛选");
    assert.equal(catalog.root.querySelectorAll("article").length, 2);
    hold = Promise.withResolvers();
    const delayed = catalog.reload();
    const previous = hold;
    hold = undefined;
    selected = "library-b";
    await catalog.reload();
    previous.resolve({ items: [asset], next_after: "stale" });
    await delayed;
    assert.equal(paths.at(-1), `${base}/assets?kind=knowledge&limit=25&knowledge_base_id=library-b`);
    assert.equal(catalog.root.querySelectorAll("article").length, 0);
    assert.match(catalog.root.textContent, /这里还没有已发布知识/);
    mock.mock.restore();
  }
});
