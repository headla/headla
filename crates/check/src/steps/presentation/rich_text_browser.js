// What a browser makes of sanitised rich text (issue #1514). For each text of `texts`: how many elements were read, and the faults.
// Each text has a frame of its own, first as the document of the frame (scripts run there), then as the HTML of an element in it (the way
// the editor sets it). A script that runs calls `alert`, which the driver replaces in every frame by a note in `__dialogs`.
// The text and the nesting of both have to be what the sanitiser wrote (issue #1542): a browser moves an element that stands where HTML
// does not allow it (a link in a link, a heading in a paragraph). `typed` holds, for each text, what it was before the sanitiser when a browser
// has to make the same of both, or null. It is only parsed, in a document of its own without scripts.
async (allowed, texts, typed) => {
  const pause = (ms) => new Promise((done) => setTimeout(done, ms));
  const LINK = /^(https?:\/\/|mailto:|tel:)/i;
  // `:` is what a browser says of an address it cannot read; such a link leads nowhere.
  const SCHEMES = ['https:', 'http:', 'mailto:', 'tel:', ':'];
  const marks = (frame) => (frame.contentWindow.__dialogs || []).length;

  const attribute = (el, { name, value }) => {
    if (el.localName === 'a') {
      if (name === 'href' && LINK.test(value) && SCHEMES.includes(el.protocol)) return null;
      if (name === 'target' && value === '_blank') return null;
      if (name === 'rel' && value === 'noopener noreferrer') return null;
    }
    return `the attribute ${name} on ${el.localName} (${JSON.stringify(value)})`;
  };

  // The nodes under `root`, without `root` itself. The parts a browser adds to every document (`skeleton`) may be there, but bare.
  const nodes = (root, skeleton) => {
    const out = { elements: 0, faults: [] };
    const walk = root.ownerDocument || root;
    const all = walk.createTreeWalker(root, NodeFilter.SHOW_ALL);
    while (all.nextNode()) {
      const node = all.currentNode;
      if (node.nodeType === Node.TEXT_NODE) continue;
      if (node.nodeType !== Node.ELEMENT_NODE) {
        out.faults.push(`a node of the kind ${node.nodeName}`);
        continue;
      }
      out.faults.push(...[...node.attributes].map((at) => attribute(node, at)).filter(Boolean));
      if (skeleton.includes(node)) continue;
      out.elements += 1;
      const html = node.namespaceURI === 'http://www.w3.org/1999/xhtml';
      if (!html || !allowed.includes(node.localName)) out.faults.push(`the element ${node.localName}`);
      if (node.localName === 'a' && !node.hasAttribute('rel')) out.faults.push('a link without rel');
    }
    return out;
  };

  // An outline is the elements by name, without attributes, and the text between them. `<` and `&` of the text are written as entities.
  const plain = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;');
  const seen = (node) => [...node.childNodes].map((child) => {
    if (child.nodeType === Node.TEXT_NODE) return plain(child.data);
    const name = child.nodeName.toLowerCase();
    return ['br', 'hr'].includes(name) ? `<${name}>` : `<${name}>${seen(child)}</${name}>`;
  }).join('');

  // The outline of what the sanitiser wrote, tag by tag as it stands there. Only the entities of a text are left to the browser: the content of
  // a `textarea` is text, whatever it holds. A line break right after `<pre>` belongs to the tag in HTML and is not part of the text.
  const decoder = document.createElement('textarea');
  const written = (html) => html.split(/(<[^>]*>)/).map((part, n, parts) => {
    if (n % 2) return part.replace(/^(<\/?[a-z0-9]+).*>$/s, '$1>');
    decoder.innerHTML = part;
    const text = parts[n - 1] === '<pre>' ? decoder.value.replace(/^\n/, '') : decoder.value;
    return plain(text);
  }).join('');

  const words = (outline) => outline.replace(/<[^>]*>/g, '');
  const differs = (where, browser, sanitiser) => {
    if (browser === sanitiser) return [];
    const what = words(browser) === words(sanitiser) ? 'nesting' : 'text';
    return [`the browser reads another ${what} in the ${where} (${JSON.stringify(browser)}) than was written (${JSON.stringify(sanitiser)})`];
  };

  const frames = await Promise.all(texts.map((html) => new Promise((done) => {
    const frame = document.createElement('iframe');
    frame.onload = () => done(frame);
    frame.srcdoc = html;
    document.body.append(frame);
  })));
  // The error of a picture without an address comes a moment after the load.
  await pause(100);
  const asDocument = frames.map((frame, n) => {
    const doc = frame.contentDocument;
    if (!doc || !doc.body) return { elements: 0, faults: ['the frame left the page'], ran: 0 };
    const read = nodes(doc, [doc.documentElement, doc.head, doc.body]);
    // A document drops the white space before its first word or element.
    read.faults.push(...differs('document', seen(doc.body), written(texts[n]).replace(/^[\t\n\f\r ]+/, '')));
    const ran = marks(frame);
    if (ran) read.faults.push('a script ran in the document');
    return { ...read, ran };
  });

  const holders = frames.map((frame, n) => {
    const doc = frame.contentDocument;
    if (!doc || !doc.body) return null;
    const holder = doc.createElement('div');
    doc.body.append(holder);
    holder.innerHTML = texts[n];
    return holder;
  });
  await pause(100);
  const answers = frames.map((frame, n) => {
    const { elements, faults, ran } = asDocument[n];
    if (!holders[n]) return [elements, faults];
    const read = nodes(holders[n], []);
    read.faults.push(...differs('element', seen(holders[n]), written(texts[n])));
    if (typed[n] !== null) {
      const before = new DOMParser().parseFromString(typed[n], 'text/html');
      read.faults.push(...differs('typed text', seen(before.body), written(texts[n])));
    }
    if (marks(frame) > ran) read.faults.push('a script ran in the element');
    return [elements + read.elements, [...new Set([...faults, ...read.faults])]];
  });
  frames.forEach((frame) => frame.remove());
  return answers;
}
