//! Disk throughput from the Windows PhysicalDisk performance counter set.
use anyhow::{Result, ensure};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery,
    PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

// pdh.h: PDH_FMT_NOSCALE and PDH_FMT_NOCAP100.
const BYTE_RATE: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x1000 | 0x8000);

pub(super) struct DiskReader {
    query: PDH_HQUERY,
    counters: [PDH_HCOUNTER; 2],
    buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
    primed: bool,
    warned: bool,
}

// The query and its counters have one owner, and PDH allows query handles to
// move between threads. HardwareReader moves to the collector once at startup.
// Only the collector accesses the scratch buffer, whose embedded pointers are
// read within the same call that obtains them from PDH.
unsafe impl Send for DiskReader {}

impl DiskReader {
    pub(super) fn new() -> Result<Self> {
        let mut query = PDH_HQUERY::default();
        // A null source selects the local real-time data source.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        ensure!(status == 0, "PdhOpenQueryW returned {status:#010x}");
        let mut reader = Self {
            query, counters: Default::default(), buffer: Vec::new(), primed: false, warned: false,
        };
        for (counter, path) in reader.counters.iter_mut().zip([
            w!(r"\PhysicalDisk(*)\Disk Read Bytes/sec"),
            w!(r"\PhysicalDisk(*)\Disk Write Bytes/sec"),
        ]) {
            let status = unsafe { PdhAddEnglishCounterW(query, path, 0, counter) };
            ensure!(status == 0, "PdhAddEnglishCounterW returned {status:#010x}");
        }
        Ok(reader)
    }

    pub(super) fn rates(&mut self) -> (Option<f64>, Option<f64>) {
        let collected = unsafe { PdhCollectQueryData(self.query) } == 0;
        let had_previous = std::mem::replace(&mut self.primed, collected);
        if !collected {
            self.warn_unavailable();
            return (None, None);
        }
        if !had_previous { return (None, None); }
        let [read, write] = self.counters.map(|counter| self.aggregate(counter));
        if read.is_none() || write.is_none() {
            self.warn_unavailable();
            return (None, None);
        }
        (read, write)
    }

    fn warn_unavailable(&mut self) {
        if !self.warned {
            log::warn!("PDH disk throughput unavailable");
            self.warned = true;
        }
    }

    fn aggregate(&mut self, counter: PDH_HCOUNTER) -> Option<f64> {
        let mut size = 0;
        let mut count = 0;
        let status = unsafe {
            PdhGetFormattedCounterArrayW(counter, BYTE_RATE, &mut size, &mut count, None)
        };
        if status != PDH_MORE_DATA || size == 0 { return None; }
        // The buffer starts with the aligned items and also holds their names.
        self.buffer.resize(
            (size as usize).div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()),
            PDH_FMT_COUNTERVALUE_ITEM_W::default(),
        );
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter, BYTE_RATE, &mut size, &mut count, Some(self.buffer.as_mut_ptr()),
            )
        };
        if status != 0 { return None; }
        self.buffer.get(..count as usize)?.iter().filter_map(|item| {
            if !matches!(item.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)
                || item.szName.is_null()
            {
                return None;
            }
            // A successful PDH call provides a null-terminated name and a double.
            // PhysicalDisk names start with their disk number. Exclude the
            // aggregate by accepting only these instances, independent of its
            // name. Per-disk rates avoid cumulative jumps on topology changes.
            let name = unsafe { item.szName.as_wide() };
            if !matches!(name.first(), Some(48..=57)) { return None; }
            let value = unsafe { item.FmtValue.Anonymous.doubleValue };
            (value.is_finite() && value >= 0.0).then_some(value)
        }).reduce(|sum, value| sum + value)
    }
}

impl Drop for DiskReader {
    fn drop(&mut self) {
        // Closing the query also releases every counter added to it.
        unsafe { PdhCloseQuery(self.query) };
    }
}
