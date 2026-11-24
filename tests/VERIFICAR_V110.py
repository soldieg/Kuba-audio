from pathlib import Path
import re, json
root=Path(__file__).resolve().parents[1]
main=(root/'app/src/main/java/com/mali2/inspector/MainActivity.java').read_text(encoding='utf-8')
bridge=(root/'app/src/main/java/com/mali2/inspector/JieliBridge.java').read_text(encoding='utf-8')
facts=(root/'app/src/main/java/com/mali2/inspector/DeviceFacts.java').read_text(encoding='utf-8')
gradle=(root/'app/build.gradle').read_text(encoding='utf-8')
assert 'versionName \'1.1.0\'' in gradle
assert 'androidx.collection:collection' in gradle
assert 'out.put("appVersion",version)' in main
assert 'out.put("deviceMeasurements",facts.asJson())' in main
assert 'rawEverOpened' in main
assert 'rcspSettingsResponded' in facts and '"? (sem leitura)"' in facts
assert 'getLeftDeviceQuantity()' in bridge and 'getRightDeviceQuantity()' in bridge
assert 'SEM_CONFIRMACAO_20S' in bridge
print('OK: 8 structural checks v1.1.0')