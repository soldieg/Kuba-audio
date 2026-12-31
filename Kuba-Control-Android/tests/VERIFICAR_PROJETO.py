from pathlib import Path
import xml.etree.ElementTree as ET
import re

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
    "android.permission.RECORD_AUDIO",
    "android.permission.POST_NOTIFICATIONS",
    "android.permission.FOREGROUND_SERVICE",
    "android.permission.FOREGROUND_SERVICE_SPECIAL_USE",
}

app = manifest.find("application")
assert app.attrib[ns + "icon"] == "@drawable/ic_kuba"
services = {node.get(ns + "name"): node for node in app.findall("service")}
assert set(services) == {".ProfileService", ".ModeTile"}
assert services[".ProfileService"].get(ns + "exported") == "false"
# A service that the system starts must demand the system's own permission.
assert services[".ModeTile"].get(ns + "permission") == "android.permission.BIND_QUICK_SETTINGS_TILE"
# Play Protect blocks downloaded apps that declare any of these, even when unused.
declared = (root / "app/src/main/AndroidManifest.xml").read_text("utf-8")
for blocked in ("BIND_NOTIFICATION_LISTENER_SERVICE", "BIND_ACCESSIBILITY_SERVICE", "READ_SMS", "RECEIVE_SMS"):
    assert blocked not in declared, blocked
receivers = app.findall("receiver")
assert [node.get(ns + "name") for node in receivers] == [".PanelWidget", ".MaliConnectionReceiver"]
assert [node.get(ns + "name") for node in receivers[1].findall("intent-filter/action")] == [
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
assert not list((assets / "assets").glob("mali2-*.gif"))
for phase in ("closed", "open", "reading", "connected"):
    assert (assets / f"assets/mali2-{phase}.png").is_file()
assert (assets / "assets/kuba-k.png").read_bytes() == (
    root / "app/src/main/res/drawable-nodpi/ic_kuba.png"
).read_bytes()

code = root / "app/src/main/java/com/mali2/inspector"
main = "".join((code / name).read_text("utf-8") for name in ("MainActivity.kt", "DeviceLink.kt"))
assert not list((root / "app/src").rglob("*.java"))
for token in (
    'createRfcommSocketToServiceRecord',
    'AncIdentity.connect(socket.inputStream, socket.outputStream)',
    'setNegativeButton(R.string.no, null)',
    'setPositiveButton(R.string.yes) { _, _ -> if (device == target) checkDevice(true) }',
    'ACTION_CREATE_DOCUMENT',
):
    assert token in main, token
assert "buildScreen()" not in main and "inspectorView" not in main
print("PASS: mídia, controles ANC, confirmação do diagnóstico e recursos da interface.")

def resource_contract(folder):
    resources = ET.parse(root / 'app/src/main/res' / folder / 'strings.xml').getroot()
    keys = {}
    for resource in resources:
        key = resource.attrib['name']
        assert key not in keys, key
        assert ''.join(resource.itertext()).strip(), key
        keys[key] = (resource.tag, len(resource), sorted(re.findall(r'%\d+\$[sd]', resource.text or '')))
    return keys


assert resource_contract('values') == resource_contract('values-en')
print("PASS: recursos PT-BR/EN, nomes, parâmetros e tamanho das listas.")

resources = resource_contract('values')
messages = (root / 'app/src/main/java/com/mali2/inspector/DeviceMessages.kt').read_text('utf-8')
faults = re.findall(r'Fault\.([A-Z_]+) -> R.string.(anc_\w+)', messages)
assert faults and all(key == 'anc_' + code.lower() for code, key in faults)
assert set(key for _, key in faults) == {key for key in resources if key.startswith('anc_')}
print(f"PASS: {len(faults)} erros ANC com mensagens localizadas.")

# Privacy rules must cover both cloud restores and direct phone transfers.
main_dir = root / "app/src/main"
application = manifest.find("application")
assert application.get(ns + "allowBackup") == "false"
assert application.get(ns + "fullBackupContent") == "@xml/backup_rules"
assert application.get(ns + "dataExtractionRules") == "@xml/data_extraction_rules"
rules = ET.parse(main_dir / "res/xml/data_extraction_rules.xml")
for channel in ("cloud-backup", "device-transfer"):
    excluded = {node.get("domain") for node in rules.findall(channel + "/exclude") if node.get("path") == "."}
    assert excluded == set("root file database sharedpref external device_root device_file device_database device_sharedpref".split())
legacy = ET.parse(main_dir / "res/xml/backup_rules.xml")
assert {node.get("domain") for node in legacy.findall("exclude") if node.get("path") == "."} == excluded
assert "Content-Security-Policy" in html and "<script>" not in html
assert (assets / "controls.js").is_file()
print("PASS: backup, transferência e scripts locais.")
