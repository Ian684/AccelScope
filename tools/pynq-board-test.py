import argparse
import json
import os
import platform
import socket
import time


def read_device_tree_model():
    try:
        with open("/proc/device-tree/model", "rb") as stream:
            return stream.read().decode("utf-8", "ignore").rstrip("\x00")
    except OSError:
        return None


def benchmark_cpu(size, rounds):
    values = list(range(1000)) * ((size + 999) // 1000)
    values = values[:size]
    samples = []
    result = None

    for _ in range(rounds):
        started = time.perf_counter()
        result = sum(values)
        samples.append((time.perf_counter() - started) * 1000)

    samples.sort()
    median = samples[len(samples) // 2]
    return {
        "size": size,
        "rounds": rounds,
        "median_ms": median,
        "samples_ms": samples,
        "sum": result,
    }


def dma_statuses(overlay):
    mmio_result = {}
    try:
        from pynq import MMIO

        for name, ip in overlay.ip_dict.items():
            if "dma" not in name.lower():
                continue
            address = ip["phys_addr"]
            registers = {}
            for label, offset in (("mm2s_dmasr", 4), ("s2mm_dmasr", 52)):
                try:
                    registers[label] = hex(MMIO(address + offset, 4).read())
                except Exception as error:
                    registers[label] = "error:" + repr(error)
            mmio_result[name] = registers
    except Exception as error:
        return {"error": repr(error)}
    return mmio_result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--overlay",
        default="/home/xilinx/pynq/overlays/base/base.bit",
    )
    parser.add_argument("--size", type=int, default=1048576)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--output")
    args = parser.parse_args()

    import pynq
    from pynq import Overlay

    overlay = Overlay(args.overlay)
    report = {
        "hostname": socket.gethostname(),
        "model": read_device_tree_model(),
        "platform": platform.platform(),
        "cpu_count": os.cpu_count(),
        "pynq": pynq.__version__,
        "overlay": overlay.bitfile_name,
        "cpu_benchmark": benchmark_cpu(args.size, args.rounds),
        "dma_status": dma_statuses(overlay),
    }

    try:
        from pynq import Device

        report["device"] = Device.devices[0].name
    except Exception as error:
        report["device"] = "error:" + repr(error)

    text = json.dumps(report, ensure_ascii=False, sort_keys=True)
    print(text)
    if args.output:
        with open(args.output, "w", encoding="utf-8") as stream:
            stream.write(text + "\n")


if __name__ == "__main__":
    main()
