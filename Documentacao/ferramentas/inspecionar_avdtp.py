"""Inspeciona sinalização AVDTP em uma captura local, sem exportar payloads."""

import argparse
import shutil
import subprocess
import sys
from pathlib import Path


def hci_handle(value):
    handle = int(value, 0)
    if not 0 <= handle <= 0xFFF:
        raise argparse.ArgumentTypeError("Informe um identificador HCI de 12 bits.")
    return handle


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captura", type=Path)
    parser.add_argument("--handle", type=hci_handle)
    args = parser.parse_args()
    if not args.captura.is_file():
        parser.error("Captura não encontrada.")
    tshark = shutil.which("tshark")
    if tshark is None:
        parser.error("Instale o TShark e adicione-o ao PATH.")

    display_filter = "btavdtp"
    if args.handle is not None:
        display_filter += f" && bthci_acl.chandle == {args.handle}"
    command = [
        tshark, "-n", "-r", str(args.captura.resolve()), "-Y", display_filter,
        "-T", "fields", "-E", "header=y", "-E", "occurrence=f",
    ]
    for field in (
        "frame.number", "frame.time_relative", "btavdtp.signal_id",
        "btavdtp.message_type", "btavdtp.media_codec_audio_type", "btavdtp.delay",
    ):
        command.extend(["-e", field])
    return subprocess.run(command, check=False).returncode


if __name__ == "__main__":
    sys.exit(main())
