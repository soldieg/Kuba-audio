import pathlib, struct, tempfile, sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / 'tools'))
from ANALISAR_BTSNOOP import parse

def packet(pkt):
    return struct.pack('>IIIIQ', len(pkt),len(pkt),0,0,0)+pkt

mac=bytes.fromhex('5C899FD48E4E')[::-1]
conn=b'\x04\x03\x0b\x00\x40\x00'+mac+b'\x01\x00'  # status 0, handle 0x0040, address
# l2cap connection request (RFCOMM psm 0x0003, local cid 0x0041)
signal=b'\x02\x01\x04\x00\x03\x00\x41\x00'
l2cap=len(signal).to_bytes(2,'little')+b'\x01\x00'+signal
remote=b'\x04\x0c\x08\x00\x40\x00\x0d\xd6\x05\x34\x12'
acl=b'\x02\x40\x20'+len(l2cap).to_bytes(2,'little')+l2cap
unknown=b'\x02\x41\x20\x05\x00\xfe\xdc\xba\x00\x00'
with tempfile.TemporaryDirectory() as td:
    path=pathlib.Path(td)/'snoop.log'
    path.write_bytes(b'btsnoop\x00'+struct.pack('>II',1,1002)+packet(conn)+packet(remote)+packet(acl)+packet(unknown))
    r=parse(path,'5C:89:9F:D4:8E:4E')
    assert r['targetHciConnections']==1,r
    assert r['targetAclPackets']==1,r
    assert r['l2capPsmRequests']=={'RFCOMM/SPP/HFP':1},r
    assert r['possibleRcspFrameMarkers']==0,r
    assert r['lmpRemoteVersion']['manufacturerCode']=='0x05D6',r
    assert r['lmpRemoteVersion']['lmpSubversion']=='0x1234',r
    print('synthetic HCI test PASSED:',r)