import sys
import verify_gui_qemu
source_sha = sys.argv.pop(1)
verify_gui_qemu.git_source_sha = lambda: source_sha
verify_gui_qemu.main()
