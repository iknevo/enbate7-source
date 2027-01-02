//! Whether another app is playing sound right now, from Core Audio's list of
//! processes: metadata only, never audio samples.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::NonNull;

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertySelector,
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyPID,
};

/// Whether any Core Audio process other than Enbate7 reports active output right
/// now, including CLI tools and daemons without a bundle identifier. `None`
/// when Core Audio's process list cannot be read.
pub(crate) fn any_other_process_running_output() -> Option<bool> {
    let own_pid = std::process::id() as i32;
    let process_objects = property_vec::<AudioObjectID>(
        kAudioObjectSystemObject as AudioObjectID,
        kAudioHardwarePropertyProcessObjectList,
    )?;
    for process_object in process_objects {
        if property_value::<i32>(process_object, kAudioProcessPropertyPID) == Some(own_pid) {
            continue;
        }
        if property_value::<u32>(process_object, kAudioProcessPropertyIsRunningOutput)
            .is_some_and(|running| running != 0)
        {
            return Some(true);
        }
    }
    Some(false)
}

fn property_address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn property_value<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let mut address = property_address(selector);
    // SAFETY: All pointers reference initialized, correctly sized stack values.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

fn property_vec<T: Copy + Default>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
) -> Option<Vec<T>> {
    let mut address = property_address(selector);
    let mut size = 0;
    // SAFETY: All pointers reference initialized, correctly sized stack values.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
        )
    };
    if status != 0 || !(size as usize).is_multiple_of(size_of::<T>()) {
        return None;
    }
    let mut values = vec![T::default(); size as usize / size_of::<T>()];
    if values.is_empty() {
        return Some(values);
    }
    // SAFETY: `values` holds the `size` bytes Core Audio may write.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::new(values.as_mut_ptr())?.cast::<c_void>(),
        )
    };
    (status == 0).then(|| {
        values.truncate(size as usize / size_of::<T>());
        values
    })
}
