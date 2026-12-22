import io
import xml.etree.ElementTree as ET
doc = """<?xml version="1.0"?>
<catalog xmlns:dc="http://purl.org/dc/elements/1.1/">
  <book id="b1" lang="en"><dc:title>Dune</dc:title><price>9.99</price></book>
  <book id="b2"><dc:title>Solaris &amp; more</dc:title><price>12.50</price><!-- note --></book>
</catalog>"""
root = ET.fromstring(doc)
ns = {"dc": "http://purl.org/dc/elements/1.1/"}
print(root.tag, len(root), [b.get("id") for b in root.findall("book")])
print([t.text for t in root.findall(".//dc:title", ns)], sum(float(p.text) for p in root.iter("price")))
print(root.find("book[@id='b2']/price").text, root.find("book").attrib)
new = ET.SubElement(root, "book", id="b3")
ET.SubElement(new, "price").text = "1 < 2"
print(ET.tostring(new, encoding="unicode"))
tree = ET.ElementTree(root)
out = io.BytesIO()
tree.write(out, encoding="utf-8", xml_declaration=True)
print(len(out.getvalue()), out.getvalue()[:60])
ET.indent(root)
print(ET.tostring(root, encoding="unicode").splitlines()[:3])
events = [(e, el.tag) for e, el in ET.iterparse(io.BytesIO(b"<a><b/><c>x</c></a>"), events=("start", "end"))]
print(events)
try:
    ET.fromstring("<a><b></a>")
except ET.ParseError as e:
    print("ParseError", e, e.position)
p = ET.XMLPullParser(["end"])
p.feed("<r><x>1</x>")
print([el.tag for _, el in p.read_events()])
p.feed("<y/></r>")
p.close()
print([el.tag for _, el in p.read_events()])
print(ET.canonicalize("<a b='2' a='1'><c/></a>"))

from xml.dom import minidom
d = minidom.parseString("<r><item n='1'>one</item><item n='2'>two</item></r>")
print([i.getAttribute("n") + ":" + i.firstChild.data for i in d.getElementsByTagName("item")])
e = d.createElement("item"); e.setAttribute("n", "3"); e.appendChild(d.createTextNode("three & 3"))
d.documentElement.appendChild(e)
print(d.toprettyxml(indent=" ").splitlines()[:4], d.documentElement.toxml()[-30:])

import xml.sax
from xml.sax.saxutils import escape, unescape, quoteattr, XMLGenerator
class H(xml.sax.ContentHandler):
    def __init__(self):
        super().__init__(); self.out = []
    def startElement(self, name, attrs):
        self.out.append(("start", name, dict(attrs)))
    def characters(self, text):
        if text.strip(): self.out.append(("text", text))
    def endElement(self, name):
        self.out.append(("end", name))
h = H()
xml.sax.parseString(b"<a x='1'><b>hi</b><b>there</b></a>", h)
print(h.out)
print(escape("a<b&c>"), unescape("&lt;&amp;"), quoteattr('say "hi"'))
s = io.StringIO()
g = XMLGenerator(s)
g.startDocument(); g.startElement("r", {"k": "v"}); g.characters("x<y"); g.endElement("r"); g.endDocument()
print(s.getvalue())
