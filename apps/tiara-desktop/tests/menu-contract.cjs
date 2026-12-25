const assert = require("node:assert/strict");

// Verify the public menu model against what the controller actually renders.
// The command order and service dispatch expectations live in each editor's test.
function checkMenu(exported, rendered, commandCount)
{
  assert.equal(new Set(exported.map((item) => item.id)).size, exported.length);
  assert.deepEqual(rendered.map((item) => item.id), exported.map((item) => item.id));
  const addresses = new Set();
  for (const [index, item] of exported.entries())
  {
    const actual = rendered[index];
    assert.equal(actual.label, item.caption.replace("&", ""), item.id);
    assert.equal(actual.separator, item.separator, item.id);
    if (item.shortcut)
    {
      assert.equal(actual.shortcut, item.shortcut, item.id);
    }
    const key = item.caption.indexOf("&");
    assert.equal(actual.accelerator, key < 0 ? undefined : key, item.id);
    assert.deepEqual((actual.children ?? actual.items ?? []).map((child) => child.id),
      (item.children ?? []).map((child) => child.id), item.id);
    if (item.children || item.separator)
    {
      assert.equal(item.handler, undefined);
      assert.equal(item.address, undefined);
      assert.equal(actual.run, undefined);
    }
    else
    {
      assert.equal(item.handler, item.id + "Click");
      assert.match(item.address, /^[0-9a-f]{8}$/);
      addresses.add(item.address);
    }
  }
  assert.equal(addresses.size, commandCount);
}

module.exports = { checkMenu };
