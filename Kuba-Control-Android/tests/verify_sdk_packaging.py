"""Check that the app ships its own controls without the legacy inspector."""
import struct
import sys
from zipfile import ZipFile
from pathlib import Path

REQUIRED = {
    b"Lcom/mali2/inspector/MainActivity;",
    b"Lcom/mali2/inspector/MediaCard;",
    b"Lcom/mali2/inspector/MaliConnectionReceiver;",
    b"Lcom/mali2/inspector/AncIdentity;",
}


def defined_classes(dex):
    (strings, types, classes) = (struct.unpack_from("<II", dex, offset)
                                 for offset in (56, 64, 96))
    for index in range(classes[0]):
        type_index = struct.unpack_from("<I", dex, classes[1] + 32 * index)[0]
        string_index = struct.unpack_from("<I", dex, types[1] + 4 * type_index)[0]
        offset = struct.unpack_from("<I", dex, strings[1] + 4 * string_index)[0]
        while dex[offset] & 0x80:
            offset += 1
        descriptor = dex[offset + 1:dex.index(0, offset + 1)]
        yield descriptor


with ZipFile(sys.argv[1]) as apk:
    shared = Path(__file__).resolve().parents[2] / "docs/controles/shared"
    for script in ("pt.js", "en.js", "audio-ui.js"):
        assert apk.read("assets/" + script) == (shared / script).read_bytes(), script
    found = {descriptor for path in apk.namelist()
             if path.startswith("classes") and path.endswith(".dex")
             for descriptor in defined_classes(apk.read(path))}
if missing := REQUIRED - found:
    sys.exit("Missing app classes in APK: " + ", ".join(c.decode() for c in sorted(missing)))
for legacy in (b"JieliBridge", b"BleBatteryScan", b"DemoPanel", b"SdkConnectionState", b"MediaCardAccess"):
    assert b"Lcom/mali2/inspector/" + legacy + b";" not in found, legacy
assert not any(item.startswith(b"Lcom/jieli/") for item in found)
print("Kuba Mali 2 controls present; legacy inspector and JieLi SDK absent.")
