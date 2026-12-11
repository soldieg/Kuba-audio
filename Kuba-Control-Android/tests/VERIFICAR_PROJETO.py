from pathlib import Path
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parent.parent
ns = "{http://schemas.android.com/apk/res/android}"
manifest = ET.parse(root / "app/src/main/AndroidManifest.xml").getroot()
permissions = {
    node.attrib[ns + "name"]
    for node in manifest.findall("uses-permission")
    if node.get("{http://schemas.android.com/tools}node") != "remove"
}
assert permissions == {
    "android.permission.BLUETOOTH",
    "android.permission.BLUETOOTH_CONNECT",
    "android.permission.MODIFY_AUDIO_SETTINGS",
    "android.permission.POST_NOTIFICATIONS",
}

app = manifest.find("application")
assert app.attrib[ns + "icon"] == "@drawable/ic_kuba"
assert not app.findall("service"), "O aplicativo não precisa de serviços de notificação"
receivers = app.findall("receiver")
assert [node.get(ns + "name") for node in receivers] == [".MaliConnectionReceiver"]
assert [node.get(ns + "name") for node in receivers[0].findall("intent-filter/action")] == [
    "android.bluetooth.a2dp.profile.action.CONNECTION_STATE_CHANGED"
]

assets = root / "app/src/main/assets/cuba_v4"
html = (assets / "index.html").read_text("utf-8")
assert html.index('id="midia"') < html.index('id="diagnostico"')
for button in ("ganhos", "info", "exportar-anc", "prev", "toggle", "next", "volume-up", "volume-down"):
    assert f'data-command="{button}"' in html
for retired in ("diagnostics", "curvas-anc", "battery"):
    assert f'data-command="{retired}"' not in html
assert 'class="media-art"' not in html
assert 'media-access' not in html
assert (assets / "assets/mali2-disconnection.gif").is_file()
assert (assets / "assets/kuba-k.png").read_bytes() == (
    root / "app/src/main/res/drawable-nodpi/ic_kuba.png"
).read_bytes()

main = (root / "app/src/main/java/com/mali2/inspector/MainActivity.java").read_text("utf-8")
for token in (
    'createRfcommSocketToServiceRecord',
    'AncIdentity.connect(socket.getInputStream(), socket.getOutputStream())',
    'setNegativeButton("Não", null)',
    'setPositiveButton("Sim", (dialog, which) -> checkDevice(true))',
    'ACTION_CREATE_DOCUMENT',
):
    assert token in main, token
assert "buildScreen()" not in main and "inspectorView" not in main
print("PASS: mídia, controles ANC, confirmação do diagnóstico e recursos da interface.")
