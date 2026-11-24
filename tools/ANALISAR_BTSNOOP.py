#!/usr/bin/env python3
"""Offline privacy-preserving summary for Android BTSnoop H4 logs (no decryption).
Only reports packets attributed to the user-selected target MAC and protocol counts.
It does not extract encryption keys, media content, or authentication payloads.
"""
import argparse
import collections
import json
import pathlib
import struct
import sys

PSM_LABELS = {1: 'SDP', 3: 'RFCOMM/SPP/HFP', 0x17: 'AVCTP/AVRCP', 0x19: 'AVDTP/A2DP', 0x1b: 'AVCTP browsing'}


def parse(path, target_mac):
    target = bytes.fromhex(target_mac.replace(':', '').replace('-', ''))[::-1]
    result = {'format': 'btsnoop/H4', 'target': target_mac.upper(), 'records': 0,
              'targetHciConnections': 0, 'targetAclPackets': 0, 'targetAclBytes': 0,
              'l2capPsmRequests': {}, 'possibleRcspFrameMarkers': 0,
              'hfpAtMarkers': 0, 'l2capSignallingPackets': 0, 'lmpRemoteVersion': None,
              'note': 'Counts and markers only: not RCSP authentication, firmware, codec or decryption.'}
    handles = set()
    psm_counts = collections.Counter()
    with open(path, 'rb') as f:
        head = f.read(16)
        if len(head) != 16 or head[:8] != b'btsnoop\x00':
            raise ValueError('Invalid BTSnoop header (expected btsnoop\\0)')
        version, datalink = struct.unpack('>II', head[8:])
        if version != 1 or datalink != 1002:
            raise ValueError(f'BTSnoop version={version}, datalink={datalink}: expected H4 datalink 1002')
        while True:
            header = f.read(24)
            if not header:
                break
            if len(header) != 24:
                raise ValueError('Truncated record header')
            original, included, flags, drops, timestamp = struct.unpack('>IIIIQ', header)
            if included > original or included > 1024 * 1024:
                raise ValueError('Invalid or oversized packet')
            packet = f.read(included)
            if len(packet) != included:
                raise ValueError('Truncated packet')
            result['records'] += 1
            if not packet:
                continue
            if packet[0] == 4 and len(packet) >= 3:
                event_code, n = packet[1:3]
                payload = packet[3:3+n]
                if event_code == 3 and len(payload) >= 11 and payload[0] == 0:
                    handle = int.from_bytes(payload[1:3], 'little') & 0xfff
                    if payload[3:9] == target:
                        handles.add(handle)
                        result['targetHciConnections'] += 1
                elif event_code == 12 and len(payload) >= 8 and payload[0] == 0:
                    handle = int.from_bytes(payload[1:3], 'little') & 0xfff
                    if handle in handles:
                        manufacturer = int.from_bytes(payload[4:6], 'little')
                        subversion = int.from_bytes(payload[6:8], 'little')
                        result['lmpRemoteVersion'] = {
                            'lmpVersion': payload[3],
                            'manufacturerCode': f'0x{manufacturer:04X}',
                            'company': 'Zhuhai Jieli Technology Co., Ltd.' if manufacturer == 0x05D6 else 'Unknown / see Bluetooth SIG assigned numbers',
                            'lmpSubversion': f'0x{subversion:04X}',
                            'note': 'Bluetooth HCI remote version; not a firmware string or exact chip model.'
                        }
                elif event_code == 5 and len(payload) >= 4:
                    handle = int.from_bytes(payload[1:3], 'little') & 0xfff
                    handles.discard(handle)
                continue
            if packet[0] != 2 or len(packet) < 9:
                continue
            handle = int.from_bytes(packet[1:3], 'little') & 0xfff
            if handle not in handles:
                continue
            result['targetAclPackets'] += 1
            length = int.from_bytes(packet[3:5], 'little')
            acl = packet[5:5+length]
            result['targetAclBytes'] += len(acl)
            if b'\xfe\xdc\xba' in acl:
                result['possibleRcspFrameMarkers'] += acl.count(b'\xfe\xdc\xba')
            if b'AT+' in acl or b'\r\nOK\r\n' in acl:
                result['hfpAtMarkers'] += 1
            pb = (int.from_bytes(packet[1:3], 'little') >> 12) & 3
            if pb not in (0, 2) or len(acl) < 4:
                continue
            cid = int.from_bytes(acl[2:4], 'little')
            if cid != 1:
                continue
            result['l2capSignallingPackets'] += 1
            signals = acl[4:]
            offset = 0
            while offset+4 <= len(signals):
                code, ident = signals[offset:offset+2]
                slen = int.from_bytes(signals[offset+2:offset+4], 'little')
                body = signals[offset+4:offset+4+slen]
                if len(body) != slen:
                    break
                if code == 2 and slen >= 4:
                    psm = int.from_bytes(body[:2], 'little')
                    psm_counts[PSM_LABELS.get(psm, f'PSM_0x{psm:04x}')] += 1
                offset += 4+slen
    result['l2capPsmRequests'] = dict(psm_counts)
    result['privacy'] = 'Only target-linked HCI connection handles counted. No packet bytes exported.'
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('btsnoop', type=pathlib.Path)
    ap.add_argument('--mac', default='5C:89:9F:D4:8E:4E')
    ap.add_argument('--output', type=pathlib.Path)
    args = ap.parse_args()
    if not args.btsnoop.is_file():
        ap.error('BTSnoop file not found')
    summary = parse(args.btsnoop, args.mac)
    output = json.dumps(summary, indent=2, ensure_ascii=False)
    if args.output:
        args.output.write_text(output+'\n', encoding='utf-8')
        print(f'Saved: {args.output}')
    else:
        print(output)


if __name__ == '__main__':
    main()